//! The sources here are our own, written after the shapes seen in public dbt projects.
use super::{is_template, process};
use serde_json::Value;

fn tree(source: &str) -> Value {
    let tree: Value = serde_json::from_str(&process(source)).expect("JSON");
    assert!(tree.get("error").is_none(), "{source}\n{tree}");
    tree
}

fn hash(source: &str) -> String {
    tree(source)["structural_hash"].as_str().expect("hash").to_owned()
}

fn error(source: &str) -> String {
    let answer: Value = serde_json::from_str(&process(source)).expect("JSON");
    answer["error"].as_str().unwrap_or_else(|| panic!("reads: {source}")).to_owned()
}

/// `kind:label` of every node, with the depth as dots.
fn outline(source: &str) -> Vec<String> {
    fn walk(node: &Value, depth: usize, out: &mut Vec<String>) {
        let (kind, label) = (node["node_type"].as_str().unwrap(), node["label"].as_str().unwrap());
        let label = if label == kind { String::new() } else { format!(":{label}") };
        out.push(format!("{}{kind}{label}", ".".repeat(depth)));
        for child in node["children"].as_array().into_iter().flatten() {
            walk(child, depth + 1, out);
        }
    }
    let mut out = Vec::new();
    walk(&tree(source), 0, &mut out);
    out.remove(0);
    out
}

const MODEL: &str = "{{ config(materialized='incremental', unique_key='id') }}

{% set methods = ['card', 'cash'] %}

with orders as (
    select * from {{ ref('stg_orders') }}
),

totals as (
    select
        order_id,
        {% for method in methods -%}
        sum(case when method = '{{ method }}' then amount else 0 end) as {{ method }}_amount
        {%- if not loop.last %},{% endif %}
        {% endfor %}
    from {{ source('shop', 'payments') }}
    group by 1
)

select o.id, t.card_amount
from orders o
left join totals as t on o.id = t.order_id
where o.status <> 'returned'
{% if is_incremental() %}
  and o.updated_at > (select max(updated_at) from {{ this }})
{% endif %}
";

#[test]
fn a_model_has_the_shape_of_its_query_and_its_tags() {
    assert_eq!(
        outline("with a as (\n select x, sum(y) as total from {{ ref('b') }}\n)\nselect * from a\n{% if is_incremental() %}\nwhere x > 1\n{% endif %}\n"),
        [
            ".with:WITH", "..cte:a", "...subquery", "....select:SELECT", ".....identifier:x", ".....term:total",
            "......invocation:SUM", ".......identifier:y", "....from:FROM", ".....jinja_call:ref", "......jinja_string:'b'",
            ".select:SELECT", "..operator:*", ".from:FROM", "..identifier:a", ".jinja_if", "..jinja_condition",
            "...jinja_call:is_incremental", "..where:WHERE", "...condition", "....identifier:x", "....operator:>", "....literal:1",
        ]
    );
}

#[test]
fn every_edit_of_a_model_changes_its_hash() {
    let old = hash(MODEL);
    for (from, to) in [
        ("ref('stg_orders')", "ref('stg_order')"),
        ("'shop'", "'store'"),
        ("'payments'", "'payment'"),
        ("materialized='incremental'", "materialized='table'"),
        ("unique_key='id'", "unique_key='order_id'"),
        ("['card', 'cash']", "['card', 'coupon']"),
        ("for method in methods", "for method in other_methods"),
        ("'{{ method }}'", "'{{ methods }}'"),
        ("{{ method }}_amount", "{{ method }}_total"),
        ("{{ method }}_amount", "{{ method }} _amount"),
        ("{%- if not loop.last %}", "{% if not loop.last %}"),
        ("methods -%}", "methods %}"),
        ("not loop.last", "loop.last"),
        ("%},{%", "%}{%"),
        ("is_incremental()", "not is_incremental()"),
        ("o.updated_at >", "o.updated_at >="),
        ("max(updated_at)", "min(updated_at)"),
        ("{{ this }}", "{{ that }}"),
        ("  and o.updated", "  or o.updated"),
        ("left join", "join"),
        ("group by 1", "group by 2"),
        ("'returned'", "'Returned'"),
        ("else 0", "else 1"),
        ("order_id,\n", "order_id\n"),
        ("orders o\n", "orders p\n"),
        ("{% if is_incremental() %}\n  and", "  and {% if is_incremental() %}\n"),
        ("(select max(updated_at) from {{ this }})\n{% endif %}", "{% endif %} (select max(updated_at) from {{ this }})\n"),
    ] {
        assert!(MODEL.contains(from), "{from}");
        assert_ne!(old, hash(&MODEL.replacen(from, to, 1)), "{from} -> {to}");
    }
}

#[test]
fn layout_comments_and_spelling_do_not_change_the_hash() {
    let old = hash(MODEL);
    for (from, to) in [
        ("\n", "\r\n"),
        ("\n", "\n\n"),
        ("    ", "  "),
        ("{{ ref('stg_orders') }}", "{{ref( \"stg_orders\" )}}"),
        ("unique_key='id'", "unique_key = 'id',"),
        ("with orders", "-- don't {% count\nwith orders"),
        ("with orders", "/* it's */ {# {{ gone #} WITH orders"),
        ("select ", "SELECT "),
        ("sum(", "SUM ("),
        ("<>", "!="),
        ("totals as t", "totals t"),
        ("left join", "left outer join"),
        ("1\n)", "1)"),
    ] {
        assert!(MODEL.contains(from), "{from}");
        // The comment about the tag is not one: Jinja reads it.
        if to.contains("{% count") {
            error(&MODEL.replacen(from, to, 1));
            continue;
        }
        assert_eq!(old, hash(&MODEL.replace(from, to)), "{from:?} -> {to:?}");
    }
}

#[test]
fn half_a_clause_in_a_branch_is_kept() {
    for (old, new) in [
        ("select a {% if x %} from b where {% else %} from c where d and {% endif %} e", "select a {% if x %} from b where {% else %} from c where f and {% endif %} e"),
        ("select {% if x %} coalesce( {% endif %} a {% if x %} , 0) {% endif %} from b", "select {% if x %} coalesce( {% endif %} a {% if x %} , 1) {% endif %} from b"),
        ("select case {% for i in j %} when a = {{ i }} then {% endfor %} 1 end", "select case {% for i in j %} when a = {{ i }} then {% endfor %} 2 end"),
        ("{% if x %} select ( {% endif %} a", "{% if x %} select {% endif %} a"),
        ("{% macro m(a) %} order by {{ a }} desc nulls {% endmacro %}", "{% macro m(a) %} order by {{ a }} nulls {% endmacro %}"),
    ] {
        assert_ne!(hash(old), hash(new), "{old}");
        let words = |source: &str| source.matches(|c: char| c == '(' || c == ')').count();
        let kept = |source: &str| outline(source).iter().filter(|node| node.ends_with([':', '(', ')'])).count();
        assert!(kept(old) <= words(old));
    }
}

#[test]
fn moving_a_word_out_of_a_branch_is_a_difference() {
    let inside = "select a from b {% if x %} where c and d {% endif %}";
    for other in [
        "select a from b where c and d",
        "select a from b where {% if x %} c and d {% endif %}",
        "select a from b {% if x %} where c {% endif %} and d",
        "select a from b {% if x %} where c {% else %} and d {% endif %}",
        "select a from b {% if x %} where c {% elif y %} and d {% endif %}",
        "select a from b {% for x in y %} where c and d {% endfor %}",
    ] {
        assert_ne!(hash(inside), hash(other), "{other}");
    }
}

#[test]
fn a_space_beside_a_tag_counts_only_where_words_would_touch() {
    let same = |a: &str, b: &str| assert_eq!(hash(a), hash(b), "{a}\n{b}");
    let differ = |a: &str, b: &str| assert_ne!(hash(a), hash(b), "{a}\n{b}");
    differ("select a{{ b }} from c", "select a {{ b }} from c");
    differ("select a{% if x %}_b{% endif %} from c", "select a {% if x %}_b{% endif %} from c");
    // Only the text after the block would touch.
    differ("select a{% if x %}, b{% endif %}_c from d", "select a {% if x %}, b{% endif %}_c from d");
    differ("{% for x in y %}a{% endfor %}", "{% for x in y %}a {% endfor %}");
    // The text of a macro stands beside whatever its caller writes.
    differ("{% macro m() %}a{% endmacro %}", "{% macro m() %}a {% endmacro %}");
    same("select a{% if x %} , b{% endif %} from c", "select a {% if x %} , b {% endif %} from c");
    same("select a, {% if x %}b{% endif %}, c", "select a,{% if x %} b {% endif %}, c");
    same("select a{# note #} from c", "select a from c");
    differ("select a{# note #}b from c", "select a b from c");
    same("select a{# note #}b from c", "select ab from c");
}

#[test]
fn text_in_quotes_is_exact_also_around_a_tag() {
    for (old, new) in [
        ("select 'a  {{ b }}'", "select 'a {{ b }}'"),
        ("select '{{ b }} -- c'", "select '{{ b }} -- d'"),
        ("select '{% if x %}a  b{% endif %}'", "select '{% if x %}a b{% endif %}'"),
        ("select \"{{ b }}\"", "select '{{ b }}'"),
        ("select $$ a  b {{ c }} $$", "select $$ a b {{ c }} $$"),
        ("select r'a' {{ b }}", "select r 'a' {{ b }}"),
        // Whether `\'` ends the string or not, one of these is no comment.
        ("select {{ a }}, 'b\\' -- c' d\n, 'e'", "select {{ a }}, 'b\\' -- c' f\n, 'e'"),
    ] {
        assert_ne!(hash(old), hash(new), "{old}");
    }
}

#[test]
fn jinja_in_a_comment_runs_and_the_words_around_it_do_not() {
    assert_ne!(hash("-- depends_on: {{ ref('a') }}\nselect 1"), hash("-- depends_on: {{ ref('b') }}\nselect 1"));
    assert_eq!(hash("-- depends_on: {{ ref('a') }}\nselect 1"), hash("-- needs {{ ref('a') }}\nselect 1"));
    // What a tag writes can end the comment, so the words after it may be code.
    assert_ne!(hash("-- {{ a() }} b\nselect 1"), hash("-- {{ a() }} c\nselect 1"));
    // Also after a whole macro, which has comments of its own.
    let after = |word: &str| format!("-- a\n{{%- macro b() %}}\n-- c\nd\n{{% endmacro -%}}\n{word}");
    assert_ne!(hash(&after("e")), hash(&after("f")));
    assert_ne!(hash("select /*+ BROADCAST(a) */ {{ b }}"), hash("select /*+ BROADCAST(c) */ {{ b }}"));
}

#[test]
fn a_tag_that_eats_the_end_of_a_comment_is_seen() {
    let old = "select a -- note\n{% if x %}, b {% endif %} from c";
    assert_ne!(hash(old), hash(&old.replace("{% if", "{%- if")));
    // Here a new line decides what is a comment, although no word changes.
    let old = "select a -- note\n{%- if x %} b\n c {% endif %} from d";
    assert_ne!(hash(old), hash("select a -- note\n{%- if x %} b c {% endif %} from d"));
}

#[test]
fn macros_and_their_arguments_are_nodes() {
    assert_eq!(
        outline("{% macro cents(column, scale=2) -%}\n round({{ column }} / 100, {{ scale }})\n{%- endmacro %}")[..9],
        [
            ".jinja_macro:cents", "..jinja_parameter:column", "..jinja_parameter:scale", "...jinja_number:2",
            "..whitespace_control:-%}", "..joined_text:+round", "..invocation:ROUND", "...expression", "....jinja_name:column",
        ]
    );
    let call = "{{ dbt_utils.star(from=ref('a'), except=['b']) | default(none) if x is not defined else y[1:2].z }}";
    let kinds = outline(call).join(" ");
    for kind in ["jinja_choice", "jinja_filter:default", "jinja_call:dbt_utils.star", "jinja_argument:from", "jinja_test:defined", "jinja_index", "jinja_attribute:z"] {
        assert!(kinds.contains(kind), "{kind}: {kinds}");
    }
}

#[test]
fn a_file_that_jinja_cannot_read_is_an_error() {
    for source in [
        "select {{ a", "{% if x %} select 1", "select 1 {% endif %}", "{% if x %}{% endfor %}", "{% for x in y %}{% elif z %}{% endfor %}",
        "{# note", "{{ 'a }}", "{{ (a] }}", "{% frobnicate %}", "{% if x %}{% else %}{% else %}{% endif %}", "select 'a {{ b }}", "/* {{ b }}",
    ] {
        error(source);
    }
    error(&"{% if x %}".repeat(5000));
    error(&format!("{{{{ a }}}} {}", "(".repeat(5000)));
}

#[test]
fn deep_expressions_and_odd_tags_lose_nothing() {
    let deep = |inner: &str| format!("{{{{ {}{inner}{} }}}}", "(".repeat(300), ")".repeat(300));
    assert_ne!(hash(&deep("a")), hash(&deep("b")));
    let nots = |inner: &str| format!("{{{{ {}{inner} }}}}", "not ".repeat(3000));
    assert_ne!(hash(&nots("a")), hash(&nots("b")));
    let long = |inner: &str| format!("{{{{ a{}.{inner} }}}}", "|b".repeat(3000));
    assert_ne!(hash(&long("a")), hash(&long("b")));
    // No expression, but still read word for word.
    assert_ne!(hash("{{ a b ? c }}"), hash("{{ a b ? d }}"));
    assert_eq!(hash("{% raw %}{{ a }}{% endraw %} b"), hash("{%raw%}{{ a }}{%endraw%} b"));
    assert_ne!(hash("{% ### a %} b"), hash("{% ### c %} b"));
    assert_ne!(hash("{% raw %}{{ a }}{% endraw %} b"), hash("{% raw %}{{ c }}{% endraw %} b"));
}

#[test]
fn a_deep_tree_stays_readable_as_json() {
    let deep = |inner: &str| format!("{{{{ a }}}} select {}{inner}{}", "f(".repeat(55), ")".repeat(55));
    // The engine's own reader has the same limit as this one.
    let (old, new) = (tree(&deep("b")), tree(&deep("c")));
    assert_ne!(old["structural_hash"], new["structural_hash"]);
    assert!(process(&deep("b")).contains("b\""));
}

#[test]
fn many_strings_side_by_side_are_one_flat_list() {
    let strings = |last: &str| format!("{{{{ {}'{last}' }}}}", "'a' ".repeat(10_000));
    assert_ne!(hash(&strings("b")), hash(&strings("c")));
}

#[test]
fn a_long_loop_variable_counts_to_its_end() {
    let source = |last: &str| format!("{{% for {}{last} in b %}}c{{% endfor %}}", "a".repeat(80));
    assert_ne!(hash(&source("x")), hash(&source("y")));
}

#[test]
fn positions_are_zero_based_and_ids_are_unique() {
    let source = "\nselect é, {{ ref('a') }}\n";
    let tree = tree(source);
    let call = &tree["children"][0]["children"][1];
    assert_eq!(call["label"], "ref");
    // Columns count bytes, as in the other parsers.
    let at = source.lines().nth(1).unwrap().find("ref").unwrap();
    assert_eq!((call["position"]["start_line"].as_u64(), call["position"]["start_col"].as_u64()), (Some(1), Some(at as u64)));
    fn ids<'a>(node: &'a Value, out: &mut Vec<&'a str>) {
        out.push(node["id"].as_str().unwrap());
        node["children"].as_array().into_iter().flatten().for_each(|child| ids(child, out));
    }
    let model = super::tests::tree(MODEL);
    let mut all = Vec::new();
    ids(&model, &mut all);
    let count = all.len();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), count);
    assert_eq!(process(MODEL), process(MODEL));
}

#[test]
fn ordinary_sql_is_not_taken_for_a_model() {
    for sql in [
        "", "select a from b", "select '{{1,2},{3,4}}'::int[]", "select 1 -- {{ later }}\n", "/* {% if %} */ select 1", "select \"{{a}}\" from b",
        "create function f() returns int as $$ {{ 1 }} $$", "select $body${% example %} $$ {{ 1 }}$body$;", "select {'a': {'b': 1}}", "select E'it\\'s', '{{1}}'", "select '\\', '{{1}}'",
    ] {
        assert!(!is_template(sql), "{sql}");
    }
    for model in [MODEL, "select * from {{ ref('a') }}", "{# note #} select 1", "select $1, a$b$c, {{ d }}, e$b$f", "-- depends_on: {{ ref('a') }}\nselect 1", "select 1 /* {{ source('a', 'b') }} */"] {
        assert!(is_template(model), "{model}");
    }
}
