module.exports = grammar({
  name: 'sql',

  extras: $ => [
    /\s\n/,
    /\s/,
    $.comment,
    $.marginalia,
  ],


  externals: $ => [
    $._dollar_quoted_string_start_tag,
    $._dollar_quoted_string_end_tag,
    $._dollar_quoted_string,
  ],

  conflicts: $ => [
    [$.object_reference, $._qualified_field],
    [$.object_reference],
    [$.between_expression, $.binary_expression],
    [$.time],
    [$.timestamp],
    // IntentumDiff patch: `* EXCEPT (a)` against `SELECT * EXCEPT (SELECT ...)`.
    [$.all_fields],
    // IntentumDiff patch: `f(a ARRAY<INT>)` against `f(int ARRAY)`.
    [$.function_argument, $.object_reference],
    // IntentumDiff patch: `SELECT 1 limit` against `SELECT 1 LIMIT 5`.
    [$.term],
    // IntentumDiff patch: `DROP COLUMN a, b` against `DROP COLUMN a, b INT`.
    [$.drop_column],
    // IntentumDiff patch: `f(map INT)` against `f(MAP<INT, INT>)`.
    [$.function_argument, $.generic_type],
    // IntentumDiff patch: the text body in `AS "x"` against the declaration in `AS "x" INT;`.
    [$.function_body, $.identifier],
    // IntentumDiff patch: `DEFAULT 0 NOT NULL` against `DEFAULT 0 NOT IN (1)`.
    [$._inner_default_expression, $._expression],
    // IntentumDiff patch: `x::array < 3` against `x::ARRAY<INT>`.
    [$.generic_type],
    // IntentumDiff patch: the alias in `t at (a, b)` against `t AT (OFFSET => -60)`.
    [$._soft_word, $._point_in_time],
  ],

  // One entry less in every state where an expression can start. See `rules`.
  inline: $ => [$._tsql_parameter],

  precedences: $ => [
    [
      'binary_is',
      'unary_not',
      'binary_exp',
      'binary_times',
      'binary_plus',
      'unary_other',
      'binary_other',
      'binary_in',
      'binary_compare',
      'binary_relation',
      'pattern_matching',
      'between',
      'clause_connective',
      'clause_disjunctive',
      'argument',
    ],
  ],

  word: $ => $._identifier,

  // IntentumDiff patch: a state with more than 64 entries is stored as a full row, and most
  // states inside an expression are close to that. So a word with several spellings is one
  // token(...) here, and so are operators of one precedence that no other rule uses.
  rules: {
    program: $ => seq(
      // any number of transactions, statements, or blocks with a terminating ;
      repeat(
        seq(
          choice(
            $.transaction,
            $.statement,
            $.block,
            alias($._end_transaction, $.statement),
          ),
          ';',
        ),
      ),
      // optionally, a single statement without a terminating ;
      optional(
        choice($.statement, alias($._end_transaction, $.statement)),
      ),
    ),

    // IntentumDiff patch: COMMIT and ROLLBACK can stand alone.
    _end_transaction: $ => choice($._commit, $._rollback),

    keyword_select: _ => make_keyword("select"),
    keyword_delete: _ => make_keyword("delete"),
    keyword_insert: _ => make_keyword("insert"),
    keyword_replace: _ => make_keyword("replace"),
    keyword_update: _ => make_keyword("update"),
    keyword_truncate: _ => make_keyword("truncate"),
    keyword_merge: _ => make_keyword("merge"),
    keyword_show: _ => make_keyword("show"),
    keyword_unload: _ => make_keyword("unload"),
    // IntentumDiff patch: Databricks, Spark and Snowflake keywords.
    keyword_qualify: _ => make_keyword("qualify"),
    keyword_pivot: _ => make_keyword("pivot"),
    keyword_unpivot: _ => make_keyword("unpivot"),
    keyword_tablesample: _ => make_keyword("tablesample"),
    keyword_percent: _ => make_keyword("percent"),
    keyword_bucket: _ => make_keyword("bucket"),
    keyword_cluster: _ => make_keyword("cluster"),
    keyword_zorder: _ => make_keyword("zorder"),
    keyword_extend: _ => make_keyword("extend"),
    keyword_aggregate: _ => make_keyword("aggregate"),
    keyword_minus: _ => make_keyword("minus"),
    keyword_auto: _ => make_keyword("auto"),
    keyword_include: _ => make_keyword("include"),
    keyword_into: _ => make_keyword("into"),
    keyword_overwrite: _ => make_keyword("overwrite"),
    keyword_values: _ => make_keyword("values"),
    keyword_value: _ => make_keyword("value"),
    keyword_matched: _ => make_keyword("matched"),
    keyword_set: _ => make_keyword("set"),
    keyword_from: _ => make_keyword("from"),
    keyword_left: _ => make_keyword("left"),
    keyword_right: _ => make_keyword("right"),
    keyword_inner: _ => make_keyword("inner"),
    keyword_full: _ => make_keyword("full"),
    keyword_outer: _ => make_keyword("outer"),
    keyword_cross: _ => make_keyword("cross"),
    keyword_join: _ => make_keyword("join"),
    keyword_lateral: _ => make_keyword("lateral"),
    keyword_natural: _ => make_keyword("natural"),
    keyword_on: _ => make_keyword("on"),
    keyword_off: _ => make_keyword("off"),
    keyword_where: _ => make_keyword("where"),
    keyword_order: _ => make_keyword("order"),
    keyword_group: _ => make_keyword("group"),
    keyword_partition: _ => make_keyword("partition"),
    keyword_by: _ => make_keyword("by"),
    keyword_having: _ => make_keyword("having"),
    keyword_desc: _ => make_keyword("desc"),
    keyword_asc: _ => make_keyword("asc"),
    keyword_limit: _ => make_keyword("limit"),
    keyword_offset: _ => make_keyword("offset"),
    keyword_primary: _ => make_keyword("primary"),
    keyword_create: _ => make_keyword("create"),
    keyword_alter: _ => make_keyword("alter"),
    keyword_change: _ => make_keyword("change"),
    keyword_analyze: _ => make_keyword("analyze"),
    keyword_explain: _ => make_keyword("explain"),
    keyword_verbose: _ => make_keyword("verbose"),
    keyword_modify: _ => make_keyword("modify"),
    keyword_drop: _ => make_keyword("drop"),
    keyword_add: _ => make_keyword("add"),
    keyword_table: _ => make_keyword("table"),
    keyword_tables: _ => make_keyword("tables"),
    keyword_view: _ => make_keyword("view"),
    keyword_column: _ => make_keyword("column"),
    keyword_columns: _ => make_keyword("columns"),
    keyword_materialized: _ => make_keyword("materialized"),
    keyword_tablespace: _ => make_keyword("tablespace"),
    keyword_sequence: _ => make_keyword("sequence"),
    keyword_increment: _ => make_keyword("increment"),
    keyword_minvalue: _ => make_keyword("minvalue"),
    keyword_maxvalue: _ => make_keyword("maxvalue"),
    keyword_none: _ => make_keyword("none"),
    keyword_owned: _ => make_keyword("owned"),
    keyword_start: _ => make_keyword("start"),
    keyword_restart: _ => make_keyword("restart"),
    keyword_key: _ => make_keyword("key"),
    keyword_duplicate: _ => make_keyword("duplicate"),
    keyword_as: _ => make_keyword("as"),
    keyword_distinct: _ => make_keyword("distinct"),
    keyword_constraint: _ => make_keyword("constraint"),
    keyword_filter: _ => make_keyword("filter"),
    keyword_cast: _ => token(choice(
      make_keyword("cast"),
      make_keyword("try_cast"),
      make_keyword("safe_cast"),
    )),
    keyword_separator: _ => make_keyword("separator"),
    keyword_case: _ => make_keyword("case"),
    keyword_when: _ => make_keyword("when"),
    keyword_then: _ => make_keyword("then"),
    keyword_else: _ => make_keyword("else"),
    keyword_end: _ => make_keyword("end"),
    keyword_in: _ => make_keyword("in"),
    keyword_and: _ => make_keyword("and"),
    keyword_or: _ => make_keyword("or"),
    keyword_is: _ => make_keyword("is"),
    keyword_not: _ => make_keyword("not"),
    keyword_force: _ => make_keyword("force"),
    keyword_ignore: _ => make_keyword("ignore"),
    keyword_using: _ => make_keyword("using"),
    keyword_use: _ => make_keyword("use"),
    keyword_index: _ => make_keyword("index"),
    keyword_for: _ => make_keyword("for"),
    keyword_if: _ => make_keyword("if"),
    keyword_exists: _ => make_keyword("exists"),
    keyword_auto_increment: _ => make_keyword("auto_increment"),
    keyword_generated: _ => make_keyword("generated"),
    keyword_always: _ => make_keyword("always"),
    keyword_collate: _ => make_keyword("collate"),
    keyword_character: _ => make_keyword("character"),
    keyword_engine: _ => make_keyword("engine"),
    keyword_default: _ => make_keyword("default"),
    keyword_cascade: _ => make_keyword("cascade"),
    keyword_restrict: _ => make_keyword("restrict"),
    keyword_with: _ => make_keyword("with"),
    keyword_without: _ => make_keyword("without"),
    keyword_no: _ => make_keyword("no"),
    keyword_data: _ => make_keyword("data"),
    keyword_type: _ => make_keyword("type"),
    // IntentumDiff patch: CREATE DOMAIN / CREATE OPERATOR (see patches/README.md).
    keyword_domain: _ => make_keyword("domain"),
    keyword_operator: _ => make_keyword("operator"),
    keyword_rename: _ => make_keyword("rename"),
    keyword_to: _ => make_keyword("to"),
    keyword_database: _ => make_keyword("database"),
    keyword_schema: _ => make_keyword("schema"),
    keyword_owner: _ => make_keyword("owner"),
    keyword_user: _ => make_keyword("user"),
    keyword_admin: _ => make_keyword("admin"),
    keyword_password: _ => make_keyword("password"),
    keyword_encrypted: _ => make_keyword("encrypted"),
    keyword_valid: _ => make_keyword("valid"),
    keyword_until: _ => make_keyword("until"),
    keyword_connection: _ => make_keyword("connection"),
    keyword_role: _ => make_keyword("role"),
    keyword_reset: _ => make_keyword("reset"),
    keyword_temp: _ => make_keyword("temp"),
    keyword_temporary: _ => make_keyword("temporary"),
    keyword_unlogged: _ => make_keyword("unlogged"),
    keyword_logged: _ => make_keyword("logged"),
    keyword_cycle: _ => make_keyword("cycle"),
    keyword_union: _ => make_keyword("union"),
    keyword_all: _ => make_keyword("all"),
    keyword_any: _ => make_keyword("any"),
    keyword_some: _ => make_keyword("some"),
    keyword_except: _ => make_keyword("except"),
    keyword_intersect: _ => make_keyword("intersect"),
    keyword_returning: _ => make_keyword("returning"),
    keyword_begin: _ => make_keyword("begin"),
    keyword_commit: _ => make_keyword("commit"),
    keyword_rollback: _ => make_keyword("rollback"),
    keyword_transaction: _ => make_keyword("transaction"),
    keyword_over: _ => make_keyword("over"),
    keyword_nulls: _ => make_keyword("nulls"),
    keyword_first: _ => make_keyword("first"),
    keyword_after: _ => make_keyword("after"),
    keyword_before: _ => make_keyword("before"),
    keyword_last: _ => make_keyword("last"),
    keyword_window: _ => make_keyword("window"),
    keyword_range: _ => make_keyword("range"),
    keyword_rows: _ => make_keyword("rows"),
    keyword_groups: _ => make_keyword("groups"),
    keyword_between: _ => make_keyword("between"),
    keyword_unbounded: _ => make_keyword("unbounded"),
    keyword_preceding: _ => make_keyword("preceding"),
    keyword_following: _ => make_keyword("following"),
    keyword_exclude: _ => make_keyword("exclude"),
    keyword_current: _ => make_keyword("current"),
    keyword_row: _ => make_keyword("row"),
    keyword_ties: _ => make_keyword("ties"),
    keyword_others: _ => make_keyword("others"),
    keyword_only: _ => make_keyword("only"),
    keyword_unique: _ => make_keyword("unique"),
    keyword_foreign: _ => make_keyword("foreign"),
    keyword_references: _ => make_keyword("references"),
    keyword_concurrently: _ => make_keyword("concurrently"),
    keyword_btree: _ => make_keyword("btree"),
    keyword_hash: _ => make_keyword("hash"),
    keyword_gist: _ => make_keyword("gist"),
    keyword_spgist: _ => make_keyword("spgist"),
    keyword_gin:  _ => make_keyword("gin"),
    keyword_brin: _ => make_keyword("brin"),
    // IntentumDiff patch: words of the statement forms added below.
    keyword_continue: _ => make_keyword("continue"),
    keyword_grant: _ => make_keyword("grant"),
    keyword_revoke: _ => make_keyword("revoke"),
    keyword_identity: _ => make_keyword("identity"),
    keyword_autoincrement: _ => make_keyword("autoincrement"),
    keyword_target: _ => make_keyword("target"),
    keyword_source: _ => make_keyword("source"),
    keyword_evolution: _ => make_keyword("evolution"),
    keyword_clone: _ => make_keyword("clone"),
    keyword_shallow: _ => make_keyword("shallow"),
    keyword_deep: _ => make_keyword("deep"),
    keyword_transient: _ => make_keyword("transient"),
    keyword_secure: _ => make_keyword("secure"),
    keyword_dynamic: _ => make_keyword("dynamic"),
    keyword_streaming: _ => make_keyword("streaming"),
    keyword_refresh: _ => make_keyword("refresh"),
    keyword_grants: _ => make_keyword("grants"),
    keyword_options: _ => make_keyword("options"),
    keyword_expect: _ => make_keyword("expect"),
    keyword_violation: _ => make_keyword("violation"),
    keyword_fail: _ => make_keyword("fail"),
    keyword_retain: _ => make_keyword("retain"),
    keyword_hours: _ => make_keyword("hours"),
    keyword_dry: _ => make_keyword("dry"),
    keyword_run: _ => make_keyword("run"),
    keyword_variable: _ => token(choice(make_keyword("variable"), make_keyword("var"))),
    keyword_unset: _ => make_keyword("unset"),
    keyword_deterministic: _ => make_keyword("deterministic"),
    // The first word of a statement that is read as a list of words and values.
    keyword_foreign_language: _ => token(choice(
      ...["python", "javascript", "java", "scala", "r", "js", "plpython3u"].map(word => make_keyword(word)),
    )),
    keyword_elseif: _ => token(choice(make_keyword("elseif"), make_keyword("elsif"))),
    keyword_command: _ => token(choice(
      ...["use", "describe", "desc", "refresh", "uncache", "call", "undrop", "lock", "kill",
        "list", "ls", "remove", "rm", "put", "get", "load", "msck", "execute", "attach", "detach",
        "checkpoint", "savepoint", "deallocate", "prepare", "start", "export", "raise",
      ].map(word => make_keyword(word))),
    ),
    keyword_like: _ => token(choice(
      make_keyword("like"),
      make_keyword("ilike"),
      // IntentumDiff patch: Spark, Hive, Snowflake and MySQL.
      make_keyword("rlike"),
      make_keyword("regexp")),
    ),
    // IntentumDiff patch: words of the query and expression forms added below.
    keyword_at: _ => make_keyword("at"),
    keyword_within: _ => make_keyword("within"),
    keyword_respect: _ => make_keyword("respect"),
    keyword_grouping: _ => make_keyword("grouping"),
    keyword_sets: _ => make_keyword("sets"),
    keyword_rollup: _ => make_keyword("rollup"),
    keyword_cube: _ => make_keyword("cube"),
    keyword_semi: _ => make_keyword("semi"),
    keyword_anti: _ => make_keyword("anti"),
    keyword_fetch: _ => make_keyword("fetch"),
    keyword_next: _ => make_keyword("next"),
    keyword_share: _ => make_keyword("share"),
    keyword_skip: _ => make_keyword("skip"),
    keyword_locked: _ => make_keyword("locked"),

    keyword_sample: _ => make_keyword("sample"),
    keyword_seed: _ => make_keyword("seed"),
    keyword_map: _ => make_keyword("map"),
    keyword_struct: _ => make_keyword("struct"),
    interval_unit: _ => token(choice(
      ...["year", "quarter", "month", "week", "day", "hour", "minute", "second",
        "millisecond", "microsecond", "nanosecond"].flatMap(
        unit => [make_keyword(unit), make_keyword(unit + "s")],
      ),
    )),
    keyword_similar: _ => make_keyword("similar"),
    keyword_unsigned: _ => make_keyword("unsigned"),
    keyword_zerofill: _ => make_keyword("zerofill"),
    keyword_conflict: _ => make_keyword("conflict"),
    keyword_do: _ => make_keyword("do"),
    keyword_nothing: _ => make_keyword("nothing"),
    keyword_high_priority: _ => make_keyword("high_priority"),
    keyword_low_priority: _ => make_keyword("low_priority"),
    keyword_delayed: _ => make_keyword("delayed"),
    keyword_recursive: _ => make_keyword("recursive"),
    keyword_cascaded: _ => make_keyword("cascaded"),
    keyword_local: _ => make_keyword("local"),
    keyword_current_timestamp: _ => make_keyword("current_timestamp"),
    keyword_check: _ => make_keyword("check"),
    keyword_option: _ => make_keyword("option"),
    keyword_vacuum: _ => make_keyword("vacuum"),
    keyword_wait: _ => make_keyword("wait"),
    keyword_nowait: _ => make_keyword("nowait"),
    keyword_attribute: _ => make_keyword("attribute"),
    keyword_authorization: _ => make_keyword("authorization"),
    keyword_action: _ => make_keyword("action"),
    keyword_extension: _ => make_keyword("extension"),
    keyword_copy: _ => make_keyword("copy"),
    keyword_stdin: _ => make_keyword("stdin"),
    keyword_freeze: _ => make_keyword("freeze"),
    keyword_escape: _ => make_keyword("escape"),
    keyword_encoding: _ => make_keyword("encoding"),
    keyword_force_quote: _ => make_keyword("force_quote"),
    keyword_quote: _ => make_keyword("quote"),
    keyword_force_null: _ => make_keyword("force_null"),
    keyword_force_not_null: _ => make_keyword("force_not_null"),
    keyword_header: _ => make_keyword("header"),
    keyword_match: _ => make_keyword("match"),
    keyword_program: _ => make_keyword("program"),
    keyword_plain: _ => make_keyword("plain"),
    keyword_extended: _ => make_keyword("extended"),
    keyword_main: _ => make_keyword("main"),
    keyword_storage: _ => make_keyword("storage"),
    keyword_compression: _ => make_keyword("compression"),

    keyword_trigger: _ => make_keyword('trigger'),
    keyword_function: _ => make_keyword("function"),
    keyword_returns: _ => make_keyword("returns"),
    keyword_return: _ => make_keyword("return"),
    keyword_setof: _ => make_keyword("setof"),
    keyword_atomic: _ => make_keyword("atomic"),
    keyword_declare: _ => make_keyword("declare"),
    keyword_language: _ => make_keyword("language"),
    keyword_immutable: _ => make_keyword("immutable"),
    keyword_stable: _ => make_keyword("stable"),
    keyword_volatile: _ => make_keyword("volatile"),
    keyword_leakproof: _ => make_keyword("leakproof"),
    keyword_parallel: _ => make_keyword("parallel"),
    keyword_safe: _ => make_keyword("safe"),
    keyword_unsafe: _ => make_keyword("unsafe"),
    keyword_restricted: _ => make_keyword("restricted"),
    keyword_called: _ => make_keyword("called"),
    keyword_input: _ => make_keyword("input"),
    keyword_strict: _ => make_keyword("strict"),
    keyword_cost: _ => make_keyword("cost"),
    keyword_rows: _ => make_keyword("rows"),
    keyword_support: _ => make_keyword("support"),
    keyword_definer: _ => make_keyword("definer"),
    keyword_invoker: _ => make_keyword("invoker"),
    keyword_security: _ => make_keyword("security"),
    keyword_version: _ => make_keyword("version"),
    keyword_extension: _ => make_keyword("extension"),
    keyword_out: _ => make_keyword("out"),
    keyword_inout: _ => make_keyword("inout"),
    keyword_variadic: _ => make_keyword("variadic"),
    keyword_ordinality: _ => make_keyword("ordinality"),

    keyword_session: _ => make_keyword("session"),
    keyword_isolation: _ => make_keyword("isolation"),
    keyword_level: _ => make_keyword("level"),
    keyword_serializable: _ => make_keyword("serializable"),
    keyword_repeatable: _ => make_keyword("repeatable"),
    keyword_read: _ => make_keyword("read"),
    keyword_write: _ => make_keyword("write"),
    keyword_committed: _ => make_keyword("committed"),
    keyword_uncommitted: _ => make_keyword("uncommitted"),
    keyword_deferrable: _ => make_keyword("deferrable"),
    keyword_names: _ => make_keyword("names"),
    keyword_zone: _ => make_keyword("zone"),
    keyword_immediate: _ => make_keyword("immediate"),
    keyword_deferred: _ => make_keyword("deferred"),
    keyword_constraints    : _ => make_keyword("constraints"),
    keyword_snapshot: _ => make_keyword("snapshot"),
    keyword_characteristics: _ => make_keyword("characteristics"),
    keyword_follows: _ => make_keyword("follows"),
    keyword_precedes: _ => make_keyword("precedes"),
    keyword_each: _ => make_keyword("each"),
    keyword_instead: _ => make_keyword("instead"),
    keyword_of: _ => make_keyword("of"),
    keyword_initially: _ => make_keyword("initially"),
    keyword_old: _ => make_keyword("old"),
    keyword_new: _ => make_keyword("new"),
    keyword_referencing: _ => make_keyword("referencing"),
    keyword_statement: _ => make_keyword("statement"),
    keyword_execute: _ => make_keyword("execute"),
    keyword_procedure: _ => make_keyword("procedure"),
    keyword_object_id: _ => make_keyword("object_id"),

    // Hive Keywords
    keyword_external: _ => make_keyword("external"),
    keyword_stored: _ => make_keyword("stored"),
    keyword_virtual: _ => make_keyword("virtual"),
    keyword_cached: _ => make_keyword("cached"),
    keyword_uncached: _ => make_keyword("uncached"),
    keyword_replication: _ => make_keyword("replication"),
    keyword_tblproperties: _ => make_keyword("tblproperties"),
    keyword_compute: _ => make_keyword("compute"),
    keyword_stats: _ => make_keyword("stats"),
    keyword_statistics: _ => make_keyword("statistics"),
    keyword_optimize: _ => make_keyword("optimize"),
    keyword_rewrite: _ => make_keyword("rewrite"),
    keyword_bin_pack: _ => make_keyword("bin_pack"),
    keyword_incremental: _ => make_keyword("incremental"),
    keyword_location: _ => make_keyword("location"),
    keyword_partitioned: _ => make_keyword("partitioned"),
    keyword_comment: _ => make_keyword("comment"),
    keyword_sort: _ => make_keyword("sort"),
    keyword_format: _ => make_keyword("format"),
    keyword_delimited: _ => make_keyword("delimited"),
    keyword_delimiter: _ => make_keyword("delimiter"),
    keyword_fields: _ => make_keyword("fields"),
    keyword_terminated: _ => make_keyword("terminated"),
    keyword_escaped: _ => make_keyword("escaped"),
    keyword_lines: _ => make_keyword("lines"),
    keyword_cache: _ => make_keyword("cache"),
    keyword_metadata: _ => make_keyword("metadata"),
    keyword_noscan: _ => make_keyword("noscan"),

    // Hive file formats
    keyword_parquet: _ => make_keyword("parquet"),
    keyword_rcfile: _ => make_keyword("rcfile"),
    keyword_csv: _ => make_keyword("csv"),
    keyword_textfile: _ => make_keyword("textfile"),
    keyword_avro: _ => make_keyword("avro"),
    keyword_sequencefile: _ => make_keyword("sequencefile"),
    keyword_orc: _ => make_keyword("orc"),
    keyword_avro: _ => make_keyword("avro"),
    keyword_jsonfile: _ => make_keyword("jsonfile"),

    // Operators
    is_not: $ => prec.left(seq($.keyword_is, $.keyword_not)),
    not_like: $ => seq($.keyword_not, $.keyword_like),
    at_time_zone: $ => seq($.keyword_at, $.keyword_time, $.keyword_zone),
    similar_to: $ => seq($.keyword_similar, $.keyword_to),
    not_similar_to: $ => seq($.keyword_not, $.keyword_similar, $.keyword_to),
    distinct_from: $ => seq($.keyword_is, $.keyword_distinct, $.keyword_from),
    not_distinct_from: $ => seq($.keyword_is, $.keyword_not, $.keyword_distinct, $.keyword_from),

    _temporary: $ => choice($.keyword_temp, $.keyword_temporary),
    _not_null: $ => seq($.keyword_not, $.keyword_null),
    _primary_key: $ => seq($.keyword_primary, $.keyword_key),
    _if_exists: $ => seq($.keyword_if, $.keyword_exists),
    _if_not_exists: $ => seq($.keyword_if, $.keyword_not, $.keyword_exists),
    _or_replace: $ => seq($.keyword_or, $.keyword_replace),
    _default_null: $ => seq($.keyword_default, $.keyword_null),
    _current_row: $ => seq($.keyword_current, $.keyword_row),
    _exclude_current_row: $ => seq($.keyword_exclude, $.keyword_current, $.keyword_row),
    _exclude_group: $ => seq($.keyword_exclude, $.keyword_group),
    _exclude_no_others: $ => seq($.keyword_exclude, $.keyword_no, $.keyword_others),
    _exclude_ties: $ => seq($.keyword_exclude, $.keyword_ties),
    _check_option: $ => seq($.keyword_check, $.keyword_option),
    direction: $ => choice($.keyword_desc, $.keyword_asc),

    // Types
    keyword_null: _ => make_keyword("null"),
    keyword_true: _ => make_keyword("true"),
    keyword_false: _ => make_keyword("false"),

    keyword_boolean: _ => make_keyword("boolean"),
    keyword_bit: _ => make_keyword("bit"),
    keyword_binary: _ => make_keyword("binary"),
    keyword_varbinary: _ => make_keyword("varbinary"),
    keyword_image: _ => make_keyword("image"),

    keyword_smallserial: _ => token(choice(make_keyword("smallserial"),make_keyword("serial2"))),
    keyword_serial: _ => token(choice(make_keyword("serial"),make_keyword("serial4"))),
    keyword_bigserial: _ => token(choice(make_keyword("bigserial"),make_keyword("serial8"))),
    keyword_tinyint: _ => token(choice(make_keyword("tinyint"),make_keyword("int1"))),
    keyword_smallint: _ => token(choice(make_keyword("smallint"),make_keyword("int2"))),
    keyword_mediumint: _ => token(choice(make_keyword("mediumint"),make_keyword("int3"))),
    keyword_int: _ => token(choice(make_keyword("int"), make_keyword("integer"), make_keyword("int4"))),
    keyword_bigint: _ => token(choice(make_keyword("bigint"),make_keyword("int8"))),
    keyword_decimal: _ => make_keyword("decimal"),
    keyword_numeric: _ => make_keyword("numeric"),
    keyword_real: _ => token(choice(make_keyword("real"),make_keyword("float4"))),
    keyword_float: _ => make_keyword("float"),
    keyword_double: _ => make_keyword("double"),
    keyword_precision: _ => make_keyword("precision"),
    keyword_inet: _ => make_keyword("inet"),

    keyword_money: _ => make_keyword("money"),
    keyword_smallmoney: _ => make_keyword("smallmoney"),
    keyword_varying: _ => make_keyword("varying"),

    keyword_char: _ => choice(make_keyword("char"), make_keyword("character")),
    keyword_nchar: _ => make_keyword("nchar"),
    keyword_varchar: $ => choice(
      make_keyword("varchar"),
      seq(
        make_keyword("character"),
        $.keyword_varying,
      )
    ),
    keyword_nvarchar: _ => make_keyword("nvarchar"),
    keyword_text: _ => make_keyword("text"),
    keyword_string: _ => make_keyword("string"),
    keyword_uuid: _ => make_keyword("uuid"),

    keyword_json: _ => make_keyword("json"),
    keyword_jsonb: _ => make_keyword("jsonb"),
    keyword_xml: _ => make_keyword("xml"),

    keyword_bytea: _ => make_keyword("bytea"),

    keyword_enum: _ => make_keyword("enum"),

    keyword_date: _ => make_keyword("date"),
    keyword_datetime: _ => make_keyword("datetime"),
    keyword_datetime2: _ => make_keyword("datetime2"),
    keyword_smalldatetime: _ => make_keyword("smalldatetime"),
    keyword_datetimeoffset: _ => make_keyword("datetimeoffset"),
    keyword_time: _ => make_keyword("time"),
    keyword_timestamp: _ => make_keyword("timestamp"),
    keyword_timestamptz: _ => make_keyword('timestamptz'),
    keyword_interval: _ => make_keyword("interval"),

    keyword_geometry: _ => make_keyword("geometry"),
    keyword_geography: _ => make_keyword("geography"),
    keyword_box2d: _ => make_keyword("box2d"),
    keyword_box3d: _ => make_keyword("box3d"),

    keyword_oid: _ => make_keyword("oid"),
    keyword_oids: _ => make_keyword("oids"),
    keyword_name: _ => make_keyword("name"),
    keyword_regclass: _ => make_keyword("regclass"),
    keyword_regnamespace: _ => make_keyword("regnamespace"),
    keyword_regproc: _ => make_keyword("regproc"),
    keyword_regtype: _ => make_keyword("regtype"),

    keyword_array: _ => make_keyword("array"), // not included in _type since it's a constructor literal

    _type: $ => prec.left(
      seq(
        choice(
          $.keyword_boolean,
          $.bit,
          $.binary,
          $.varbinary,
          $.keyword_image,

          $.keyword_smallserial,
          $.keyword_serial,
          $.keyword_bigserial,

          $.tinyint,
          $.smallint,
          $.mediumint,
          $.int,
          $.bigint,
          $.decimal,
          $.numeric,
          $.double,
          $.float,

          $.keyword_money,
          $.keyword_smallmoney,

          $.char,
          $.varchar,
          $.nchar,
          $.nvarchar,
          $.numeric,
          $.keyword_string,
          $.keyword_text,

          $.keyword_uuid,

          $.keyword_json,
          $.keyword_jsonb,
          $.keyword_xml,

          $.keyword_bytea,
          $.keyword_inet,

          $.enum,

          $.keyword_date,
          $.keyword_datetime,
          $.keyword_datetime2,
          $.datetimeoffset,
          $.keyword_smalldatetime,
          $.time,
          $.timestamp,
          $.keyword_timestamptz,
          prec.right(seq($.keyword_interval, optional($._interval_range))),
          $.generic_type,

          $.keyword_geometry,
          $.keyword_geography,
          $.keyword_box2d,
          $.keyword_box3d,

          $.keyword_oid,
          $.keyword_name,
          $.keyword_regclass,
          $.keyword_regnamespace,
          $.keyword_regproc,
          $.keyword_regtype,

          field("custom_type", $.object_reference),
          // IntentumDiff patch: NUMBER(38, 0) and VARCHAR2(20).
          seq(
            field("custom_type", $.object_reference),
            '(',
            choice($._size, $._precision_scale),
            ')',
          )
        ),
        optional($.array_size_definition)
      ),
    ),

    array_size_definition: $ => prec.left(
      choice(
        seq($.keyword_array, optional($._array_size_definition)),
        repeat1($._array_size_definition),
      ),
    ),

    _array_size_definition: $ => seq(
      '[',
      optional(field("size", alias($._integer, $.literal))),
      ']'
    ),

    _size: $ => field('size', alias($._natural_number, $.literal)),
    _precision: $ => field('precision', alias($._natural_number, $.literal)),
    _precision_scale: $ => seq(
      field('precision', alias($._natural_number, $.literal)),
      ',',
      field('scale', alias($._natural_number, $.literal)),
    ),

    tinyint: $ => unsigned_type($, parametric_type($, $.keyword_tinyint)),
    smallint: $ => unsigned_type($, parametric_type($, $.keyword_smallint)),
    mediumint: $ => unsigned_type($, parametric_type($, $.keyword_mediumint)),
    int: $ => unsigned_type($, parametric_type($, $.keyword_int)),
    bigint: $ => unsigned_type($, parametric_type($, $.keyword_bigint)),

    bit: $ => choice(
        $.keyword_bit,
        seq(
            $.keyword_bit,
            prec(0, parametric_type($, $.keyword_varying, ['precision'])),
        ),
        prec(1, parametric_type($, $.keyword_bit, ['precision'])),
    ),

    binary: $ => parametric_type($, $.keyword_binary, ['precision']),
    varbinary: $ => parametric_type($, $.keyword_varbinary, ['precision']),

    // TODO: should qualify against /\\b(0?[1-9]|[1-4][0-9]|5[0-4])\\b/g
    float: $  => choice(
      parametric_type($, $.keyword_float, ['precision']),
      unsigned_type($, parametric_type($, $.keyword_float, ['precision', 'scale'])),
    ),

    double: $ => choice(
      make_keyword("float8"),
      unsigned_type($, parametric_type($, $.keyword_double, ['precision', 'scale'])),
      unsigned_type($, parametric_type($, seq($.keyword_double, $.keyword_precision), ['precision', 'scale'])),
      unsigned_type($, parametric_type($, $.keyword_real, ['precision', 'scale'])),
    ),

    decimal: $ => choice(
      parametric_type($, $.keyword_decimal, ['precision']),
      parametric_type($, $.keyword_decimal, ['precision', 'scale']),
    ),
    numeric: $ => choice(
      parametric_type($, $.keyword_numeric, ['precision']),
      parametric_type($, $.keyword_numeric, ['precision', 'scale']),
    ),
    char: $ => parametric_type($, $.keyword_char),
    varchar: $ => parametric_type($, $.keyword_varchar),
    nchar: $ => parametric_type($, $.keyword_nchar),
    nvarchar: $ => parametric_type($, $.keyword_nvarchar),

    _include_time_zone: $ => seq(
      choice($.keyword_with, $.keyword_without),
      $.keyword_time,
      $.keyword_zone,
    ),
    datetimeoffset: $ => parametric_type($, $.keyword_datetimeoffset),
    time: $ => seq(
      parametric_type($, $.keyword_time),
      optional($._include_time_zone),
    ),
    timestamp: $ => seq(
      parametric_type($, $.keyword_timestamp),
      optional($._include_time_zone),
    ),
    timestamptz: $ => parametric_type($, $.keyword_timestamptz),

    enum: $ => seq(
      $.keyword_enum,
      paren_list(field("value", alias($._literal_string, $.literal)), true)
    ),

    // IntentumDiff patch: ARRAY<INT>, MAP<STRING, INT> and STRUCT<a: INT, b STRING>.
    generic_type: $ => choice(
      // With no type inside, these are names, as in CAST(x AS ARRAY).
      prec.dynamic(-1, field('name', alias(
        choice($.keyword_array, $.keyword_map, $.keyword_struct),
        $.identifier,
      ))),
      seq($.keyword_array, '<', $._type, '>'),
      seq($.keyword_map, '<', $._type, ',', $._type, '>'),
      seq($.keyword_struct, '<', comma_list($.struct_field, true), '>'),
    ),

    struct_field: $ => seq(
      field('name', $.identifier),
      optional(':'),
      field('type', $._type),
      optional($._not_null),
      optional($._column_comment),
    ),

    array: $ => choice(
      seq(
        $.keyword_array,
        choice(
          seq(
            "[",
            optional($._expression_list),
            "]"
          ),
          seq(
            "(",
            $._dml_read,
            ")",
          ),
          // IntentumDiff patch: Spark and Databricks.
          seq('(', optional($._expression_list), ')'),
        )
      ),
      // IntentumDiff patch: Snowflake, BigQuery and DuckDB.
      seq('[', optional($._expression_list), ']'),
    ),


    comment: _ => /--.*/,
    // https://stackoverflow.com/questions/13014947/regex-to-match-a-c-style-multiline-comment
    marginalia: _ => /\/\*[^*]*\*+(?:[^/*][^*]*\*+)*\//,

    transaction: $ => seq(
      $.keyword_begin,
      optional(
        $.keyword_transaction,
      ),
      optional(';'),
      repeat($._block_statement),
      choice(
        $._commit,
        $._rollback,
      ),
    ),

    _commit: $ => seq(
      $.keyword_commit,
      optional(
        $.keyword_transaction,
      ),
    ),

    _rollback: $ => seq(
      $.keyword_rollback,
      optional(
        $.keyword_transaction,
      ),
    ),

    block: $ => seq(
      $.keyword_begin,
      optional(';'),
      repeat($._block_statement),
      $.keyword_end,
    ),

    // IntentumDiff patch: IF in Databricks and Snowflake scripts, and in procedures.
    _block_statement: $ => seq(choice($.statement, $.if_statement), ';'),

    if_statement: $ => seq(
      $.keyword_if,
      field('condition', $._expression),
      $.keyword_then,
      repeat1($._block_statement),
      repeat(seq(
        $.keyword_elseif,
        field('condition', $._expression),
        $.keyword_then,
        repeat1($._block_statement),
      )),
      optional(seq($.keyword_else, repeat1($._block_statement))),
      $.keyword_end,
      $.keyword_if,
    ),

    statement: $ => seq(
      optional(seq(
        $.keyword_explain,
        optional($.keyword_analyze),
        optional($.keyword_verbose),
      )),
      choice(
        $._ddl_statement,
        $._dml_write,
        optional_parenthesis($._dml_read),
        alias($._table_pipe_query, $.pipe_query),
        // IntentumDiff patch: rows as a query of their own.
        $.values,
      ),
    ),

    _ddl_statement: $ => choice(
      $._create_statement,
      $._alter_statement,
      $._drop_statement,
      $._rename_statement,
      $._optimize_statement,
      $._merge_statement,
      $.comment_statement,
      $.set_statement,
      $.reset_statement,
      $.grant,
      $.revoke,
      $.declare_variable,
      $.command,
      alias($._show_command, $.command),
      alias($._analyze_command, $.command),
      // Not with the other CREATE statements: those can follow each other inside CREATE SCHEMA,
      // and a query that CREATE can follow is a second copy of every query state.
      $.create_streaming_table,
      $.create_object,
    ),

    // IntentumDiff patch: GRANT and REVOKE. A privilege and an object type are one or more
    // words (`ALL PRIVILEGES`, `USE CATALOG`, `ALL TABLES IN SCHEMA`), read as names, in order.
    grant: $ => seq(
      $.keyword_grant,
      $._privileges,
      $.keyword_to,
      comma_list($.grantee, true),
      optional(seq($.keyword_with, alias($.keyword_grant, $.keyword_grant), $.keyword_option)),
    ),

    revoke: $ => seq(
      $.keyword_revoke,
      $._privileges,
      $.keyword_from,
      comma_list($.grantee, true),
      optional($._drop_behavior),
    ),

    _privileges: $ => seq(
      comma_list($.privilege, true),
      optional(seq($.keyword_on, $.securable)),
    ),

    privilege: $ => seq(
      repeat1($.identifier),
      optional(alias($._column_list, $.list)),
    ),

    securable: $ => seq(
      repeat1($.object_reference),
      optional($.type_list),
    ),

    grantee: $ => repeat1($.object_reference),

    type_list: $ => paren_list($._type),

    // IntentumDiff patch: Databricks, Spark and Snowflake session variables.
    declare_variable: $ => seq(
      $.keyword_declare,
      optional($._or_replace),
      optional($.keyword_variable),
      comma_list(field('name', $.identifier), true),
      optional(field('type', $._type)),
      optional(seq(choice($.keyword_default, '='), field('value', $._declared_value))),
    ),

    _variable_name: $ => field('name', alias($.keyword_variable, $.identifier)),

    // Not any expression: each new place that takes one adds hundreds of states to the parser.
    _declared_value: $ => choice(
      $.literal,
      $.parameter,
      $.invocation,
      $.cast,
      $.subquery,
      $.parenthesized_expression,
      alias($._qualified_field, $.field),
    ),

    // IntentumDiff patch: a statement that only names an action and its arguments, such as
    // USE CATALOG main or CALL refresh(1). Its words are read as identifiers, in order, so any
    // change to them is a change to the statement.
    command: $ => prec.right(seq(
      field('name', choice($.keyword_command, $.keyword_cache)),
      repeat($._command_item),
    )),

    // IntentumDiff patch: Postgres.
    _analyze_command: $ => seq(
      $.keyword_analyze,
      optional($.keyword_verbose),
      comma_list(seq($.object_reference, optional(alias($._column_list, $.list))), true),
    ),

    // IntentumDiff patch: SHOW GRANTS ON TABLE t and the like.
    _show_command: $ => prec.right(seq(
      $.keyword_show,
      $._command_item,
      repeat($._command_item),
    )),

    _command_item: $ => choice(
      $.object_reference,
      alias($._stage, $.object_reference),
      $.list,
      $.command_option,
      alias($._option_literal, $.literal),
      ',',
    ),

    command_option: $ => prec(1, seq(
      field('name', $.object_reference),
      choice('=', '=>'),
      field('value', choice(
        $.object_reference,
        alias($._option_literal, $.literal),
        $.list,
      )),
    )),




    _cte: $ => seq(
        $.keyword_with,
        optional($.keyword_recursive),
        $.cte,
        repeat(
            seq(
              ',',
              $.cte,
            ),
        ),
    ),

    _dml_write: $ => seq(
      seq(
        optional(
          $._cte,
        ),
        choice(
          $._delete_statement,
          $._insert_statement,
          $._update_statement,
          $._truncate_statement,
          $._copy_statement,
          $.copy_into,
        ),
      ),
    ),

    _dml_read: $ => seq(
      optional(optional_parenthesis($._cte)),
      optional_parenthesis(
        choice(
          $._select_statement,
          $.set_operation,
          $.pipe_query,
          $._show_statement,
          $._unload_statement,
        ),
      ),
    ),

    // athena
    _unload_statement: $ => seq(
      $.keyword_unload,
      wrapped_in_parenthesis($._select_statement),
      $.keyword_to,
      $._single_quote_string,
      $.storage_parameters,
    ),

    _show_statement: $ => seq(
      $.keyword_show,
      choice(
        $._show_create,
        $.keyword_all, // Postgres
        $._show_tables, // trino/presto
      ),
    ),

    _show_tables: $ => seq(
      $.keyword_tables,
      optional(seq(choice($.keyword_from, $.keyword_in), $._qualified_field)),
      optional(seq($.keyword_like, $._expression))
    ),

    _show_create: $ => seq(
      $.keyword_create,
      choice(
        // Trino/Presto/MySQL
        $.keyword_schema,
        $.keyword_table,
        seq(optional($.keyword_materialized), $.keyword_view),
        // MySQL
        $.keyword_user,
        $.keyword_trigger,
        $.keyword_procedure,
        $.keyword_function
      ),
      $.object_reference
    ),

    cte: $ => seq(
      $.identifier,
      optional(paren_list(field("argument", $.identifier))),
      $.keyword_as,
      optional(
        seq(
          optional($.keyword_not),
          $.keyword_materialized,
        ),
      ),
      wrapped_in_parenthesis(
        alias(
          choice($._dml_read, $._dml_write, $.values),
          $.statement,
        ),
      ),
    ),

    set_operation: $ => prec.right(seq(
      $._set_operand,
      repeat1(
        seq(
          field(
            "operation",
            choice(
              seq($.keyword_union, optional(choice($.keyword_all, $.keyword_distinct))),
              seq($.keyword_except, optional(choice($.keyword_all, $.keyword_distinct))),
              seq($.keyword_intersect, optional(choice($.keyword_all, $.keyword_distinct))),
              seq($.keyword_minus, optional(choice($.keyword_all, $.keyword_distinct))),
            ),
          ),
          $._set_operand,
        ),
      ),
    )),

    _set_operand: $ => choice(
      $._select_statement,
      // IntentumDiff patch: a nested set operation.
      seq('(', $.set_operation, ')'),
    ),

    _select_statement: $ => choice(
      prec(-1, $._plain_select),
      // IntentumDiff patch: a query in parentheses can be sorted and limited from outside.
      prec.right(seq(
        '(',
        $._plain_select,
        ')',
        optional($.order_by),
        optional($._limit_clause),
      )),
    ),

    _plain_select: $ => prec.right(seq(
      $.select,
      optional(
        seq(
          $.keyword_into,
          $.select_expression,
        ),
      ),
      optional(choice($.from, $._select_tail)),
    )),

    // IntentumDiff patch: a query with no FROM can still sort and limit.
    _select_tail: $ => prec.right(choice(
      seq($.order_by, optional($._after_order)),
      $._after_order,
    )),

    comment_statement: $ => seq(
      $.keyword_comment,
      $.keyword_on,
      $._comment_target,
      $.keyword_is,
      choice(
        $.keyword_null,
        alias($._literal_string, $.literal),
      ),
    ),

    _argmode: $ => choice(
      $.keyword_in,
      $.keyword_out,
      $.keyword_inout,
      $.keyword_variadic,
      seq($.keyword_in, $.keyword_out),
    ),

    function_argument: $ => seq(
      optional($._argmode),
      optional(choice(
        $.identifier,
        // IntentumDiff patch: a parameter of the name `map` or `struct`.
        alias(choice($.keyword_map, $.keyword_struct), $.identifier),
      )),
      $._type,
      optional(
        seq(
          choice($.keyword_default, '='),
          $.literal,
        ),
      ),
    ),

    function_arguments: $ => paren_list(
      $.function_argument,
      false,
    ),

    _comment_target: $ => choice(
      // TODO: access method
      // TODO: aggregate
      $.cast,
      // TODO: collation
      seq($.keyword_column, alias($._qualified_field, $.object_reference)),
      // TODO: constraint (on domain)
      // TODO: conversion
      seq($.keyword_database, $.identifier),
      // TODO: domain
      seq($.keyword_extension, $.object_reference),
      // TODO: event trigger
      // TODO: foreign data wrapper
      // TODO: foreign table
      seq($.keyword_function, $.object_reference, optional($.function_arguments)),
      seq($.keyword_index, $.object_reference),
      // TODO: large object
      seq($.keyword_materialized, $.keyword_view, $.object_reference),
      // TODO: operator (|class|family)
      // TODO: policy
      // TODO: (procedural) language
      // TODO: procedure
      // TODO: publication
      seq($.keyword_role, $.identifier),
      // TODO: routine
      // TODO: rule
      seq($.keyword_schema, $.identifier),
      seq($.keyword_sequence, $.object_reference),
      // TODO: server
      // TODO: statistics
      // TODO: subscription
      seq($.keyword_table, $.object_reference),
      seq($.keyword_tablespace, $.identifier),
      // TODO: text search (configuration|dictionary|parser|template)
      // TODO: transform for
      seq($.keyword_trigger, $.identifier, $.keyword_on, $.object_reference),
      seq($.keyword_type, $.identifier),
      seq($.keyword_view, $.object_reference),
    ),

    select: $ => seq(
      $.keyword_select,
      seq(
        optional($.keyword_distinct),
        $.select_expression,
      ),
    ),

    select_expression: $ => seq(
      $.term,
      repeat(
        seq(
          ',',
          $.term,
        ),
      ),
    ),

    term: $ => seq(
      field(
        'value',
        choice(
          $.all_fields,
          $._expression,
        ),
      ),
      optional(choice(
        $._alias,
        // IntentumDiff patch: `SELECT 1 limit`. A clause word with nothing after it is a name.
        field('alias', alias(
          choice($.keyword_limit, $.keyword_offset, $.keyword_minus),
          $.identifier,
        )),
      )),
    ),

    _truncate_statement: $ => seq(
      $.keyword_truncate,
      optional($.keyword_table),
      optional($.keyword_only),
      comma_list($.object_reference),
      // IntentumDiff patch: Postgres and Spark.
      optional($.table_partition),
      optional(seq(choice($.keyword_restart, $.keyword_continue), $.keyword_identity)),
      optional($._drop_behavior),
    ),

    _delete_statement: $ => seq(
      $.delete,
      alias($._delete_from, $.from),
      optional($.returning),
    ),

    _delete_from: $ => seq(
      $.keyword_from,
      optional(
        $.keyword_only,
      ),
      $.object_reference,
      // IntentumDiff patch: an alias, and Postgres and Snowflake USING.
      optional($._alias),
      optional(seq($.keyword_using, comma_list($.relation, true))),
      optional($.where),
      optional($.order_by),
      optional($.limit),
    ),

    delete: $ => seq(
      $.keyword_delete,
      optional($.index_hint),
    ),

    _create_statement: $ => seq(
      choice(
        $.create_table,
        $.create_view,
        $.create_materialized_view,
        $.create_index,
        $.create_function,
        $.create_type,
        $.create_domain,
        $.create_operator,
        $.create_database,
        $.create_role,
        $.create_sequence,
        $.create_extension,
        $.create_trigger,
        prec.left(seq(
          $.create_schema,
          repeat($._create_statement),
        )),
      ),
    ),

    _table_settings: $ => choice(
      $.table_partition,
      $.stored_as,
      $.storage_location,
      $.table_sort,
      $.row_format,
      seq(
        $.keyword_tblproperties,
        paren_list($.table_property, true),
      ),
      seq($.keyword_without, $.keyword_oids),
      $.storage_parameters,
      $.using_format,
      $.cluster_by,
      $.table_option,
      $._column_comment,
      seq($.keyword_options, paren_list($.table_property, true)),
      $._copy_grants,
    ),

    _copy_grants: $ => seq($.keyword_copy, $.keyword_grants),

    // IntentumDiff patch: Spark and Databricks table clauses.
    using_format: $ => seq($.keyword_using, field('format', $.identifier)),

    cluster_by: $ => seq(
      $.keyword_cluster,
      $.keyword_by,
      choice(
        paren_list($._expression),
        $.keyword_auto,
        $.keyword_none,
      ),
    ),

    // 'key' = 'value' or a.dotted.key = value.
    table_property: $ => seq(
      field('name', choice($.object_reference, alias($._literal_string, $.literal))),
      '=',
      field('value', choice(alias($._option_literal, $.literal), $.identifier)),
    ),

    // $.literal without `type 'text'` casts, which would swallow the next option.
    _option_literal: $ => choice(
      $._integer,
      $._decimal_number,
      $._literal_string,
      $.keyword_true,
      $.keyword_false,
      $.keyword_null,
    ),

    storage_parameters: $ => seq(
      $.keyword_with,
      paren_list(
        seq($.identifier, optional(seq('=', choice($.literal, $.array)))),
        true
      ),
    ),

    // left precedence because 'quoted' table options otherwise conflict with
    // `create function` string bodies; if you remove this precedence you will
    // have to also disable the `_literal_string` choice for the `name` field
    // in =-assigned `table_option`s
    create_table: $ => prec.left(
      seq(
        $.keyword_create,
        optional($._or_replace),
        optional(
          choice(
            $._temporary,
            $.keyword_unlogged,
            $.keyword_external,
            $.keyword_transient,
            $.keyword_dynamic,
          )
        ),
        $.keyword_table,
        optional($._if_not_exists),
        $.object_reference,
        choice(
          seq(
            $.column_definitions,
            repeat($._table_settings),
            optional(
              seq(
                $.keyword_as,
                $._select_statement,
              ),
            )
          ),
          seq(
            repeat($._table_settings),
            seq(
              $.keyword_as,
              $.create_query,
            ),
          ),
          // IntentumDiff patch: a table that takes its columns from its files or its options.
          prec(-1, repeat1($._table_settings)),
          seq($.table_clone, repeat($._clone_setting)),
          seq($.keyword_like, $.object_reference, repeat($._table_settings)),
        ),
      ),
    ),

    _clone_setting: $ => choice(
      $.storage_location,
      seq($.keyword_tblproperties, paren_list($.table_property, true)),
      $._column_comment,
      $._copy_grants,
    ),

    table_clone: $ => prec.right(seq(
      optional(choice($.keyword_shallow, $.keyword_deep)),
      $.keyword_clone,
      $.object_reference,
      optional(choice($.time_travel, alias($._point_in_time, $.time_travel))),
    )),

    // IntentumDiff patch: Databricks pipelines.
    create_streaming_table: $ => prec.right(seq(
      $.keyword_create,
      optional(choice($._or_replace, $._or_refresh)),
      $.keyword_streaming,
      $.keyword_table,
      optional($._if_not_exists),
      $.object_reference,
      optional(choice($.column_definitions, $.expectations)),
      repeat($._table_settings),
      optional(seq($.keyword_as, $.create_query)),
    )),

    _or_refresh: $ => seq($.keyword_or, $.keyword_refresh),

    expectations: $ => paren_list($.expectation, true),

    expectation: $ => seq(
      $.keyword_constraint,
      field('name', $.identifier),
      $.keyword_expect,
      wrapped_in_parenthesis($._expression),
      optional(seq(
        $.keyword_on,
        $.keyword_violation,
        choice(seq($.keyword_drop, $.keyword_row), seq($.keyword_fail, $.keyword_update)),
      )),
    ),

    // IntentumDiff patch: any other object, such as a catalog, volume, stage, stream or task.
    create_object: $ => prec.right(seq(
      $.keyword_create,
      optional($._or_replace),
      repeat1($.object_reference),
      optional(seq($._if_not_exists, $.object_reference)),
      repeat(choice(
        $.object_property,
        $._column_comment,
        seq($.keyword_on, optional($.keyword_table), $.object_reference),
        $.keyword_with,
      )),
      optional(seq($.keyword_as, alias(choice($._dml_write, $._dml_read), $.statement))),
    )),

    object_property: $ => seq(
      field('name', $.identifier),
      '=',
      field('value', choice(
        alias($._option_literal, $.literal),
        $.object_reference,
        $.copy_option_list,
      )),
    ),


    reset_statement: $ => seq(
      $.keyword_reset,
      choice(
        $.object_reference,
        $.keyword_all,
        seq($.keyword_session, $.keyword_authorization),
        $.keyword_role,
      ),
    ),

    _transaction_mode: $ => seq(
      $.keyword_isolation,
      $.keyword_level,
      choice(
        $.keyword_serializable,
        seq($.keyword_repeatable, $.keyword_read),
        seq($.keyword_read, $.keyword_committed),
        seq($.keyword_read, $.keyword_uncommitted),
      ),
      choice(
        seq($.keyword_read, $.keyword_write),
        seq($.keyword_read, $.keyword_only),
      ),
      optional($.keyword_not),
      $.keyword_deferrable,
    ),

    set_statement: $ => seq(
      $.keyword_set,
      choice(
        // IntentumDiff patch: a session variable, or a setting with a long dotted name.
        // A setting of the name `variable` is still a setting.
        seq(
          alias($._variable_name, $.object_reference),
          '=',
          choice($.literal, $.keyword_default, $.identifier, $.keyword_on, $.keyword_off),
        ),
        seq(
          $.keyword_variable,
          choice($.object_reference, alias($._column_list, $.list)),
          '=',
          choice($._declared_value, $.keyword_default),
          repeat(seq(',', $.object_reference, '=', choice($._declared_value, $.keyword_default))),
        ),
        seq(
          $.identifier, '.', $.identifier, '.', $.identifier, repeat1(seq('.', $.identifier)),
          '=',
          choice($.literal, $.identifier),
        ),
        seq(
          optional(choice($.keyword_session, $.keyword_local)),
          choice(
            seq(
              $.object_reference,
              choice($.keyword_to, '='),
              choice(
                $.literal,
                $.keyword_default,
                $.identifier,
                $.keyword_on,
                $.keyword_off,
              ),
            ),
            seq($.keyword_schema, $.literal),
            seq($.keyword_names, $.literal),
            seq($.keyword_time, $.keyword_zone, choice($.literal, $.keyword_local, $.keyword_default)),
            seq($.keyword_session, $.keyword_authorization, choice($.identifier, $.keyword_default)),
            seq($.keyword_role, choice($.identifier, $.keyword_none)),
          ),
        ),
        seq($.keyword_constraints, choice($.keyword_all, comma_list($.identifier, true)), choice($.keyword_deferred, $.keyword_immediate)),
        seq($.keyword_transaction, $._transaction_mode),
        seq($.keyword_transaction, $.keyword_snapshot, $._transaction_mode),
        seq($.keyword_session, $.keyword_characteristics, $.keyword_as, $.keyword_transaction, $._transaction_mode),
      ),
    ),

    create_query: $ => $._dml_read,

    create_view: $ => prec.right(
      seq(
        $.keyword_create,
        optional($._or_replace),
        optional($.keyword_secure),
        optional($._temporary),
        optional($.keyword_recursive),
        $.keyword_view,
        optional($._if_not_exists),
        $.object_reference,
        optional(paren_list(seq($.identifier, optional($._column_comment)))),
        repeat($._view_setting),
        $.keyword_as,
        $.create_query,
        optional(
          seq(
            $.keyword_with,
            optional(
              choice(
                $.keyword_local,
                $.keyword_cascaded,
              )
            ),
            $._check_option,
          ),
        ),
      ),
    ),

    // IntentumDiff patch: Databricks, Spark and Snowflake.
    _view_setting: $ => choice(
      $._column_comment,
      seq($.keyword_comment, '=', alias($._literal_string, $.literal)),
      seq($.keyword_tblproperties, paren_list($.table_property, true)),
      $._copy_grants,
    ),

    create_materialized_view: $ => prec.right(
      seq(
        $.keyword_create,
        optional(choice($._or_replace, $._or_refresh)),
        $.keyword_materialized,
        $.keyword_view,
        optional($._if_not_exists),
        $.object_reference,
        optional(paren_list(seq($.identifier, optional($._column_comment)))),
        repeat(choice($._view_setting, $.cluster_by, $.table_partition)),
        $.keyword_as,
        $.create_query,
        optional(
          choice(
            seq(
              $.keyword_with,
              $.keyword_data,
            ),
            seq(
              $.keyword_with,
              $.keyword_no,
              $.keyword_data,
            )
          )
        )
      ),
    ),

    // This is only used in create function statement, it is not needed to check
    // the start tag match the end one. The usage of this syntax in other
    // context is done by _dollar_string.
    dollar_quote: () => /\$[^\$]*\$/,

    create_function: $ => seq(
      $.keyword_create,
      optional($._or_replace),
      // IntentumDiff patch: a procedure has the same form, and may return nothing.
      optional(choice($._temporary, $.keyword_secure)),
      choice($.keyword_function, $.keyword_procedure),
      optional($._if_not_exists),
      $.object_reference,
      optional($.function_arguments),
      optional(seq(
        $.keyword_returns,
        choice(
          $._type,
          seq($.keyword_setof, $._type),
          seq($.keyword_table, $.column_definitions),
          $.keyword_trigger,
        ),
      )),
      repeat(
        $._function_setting,
      ),
      // ensure that there's only one function body -- other specifiers are less
      // variable but the body can have all manner of conflicting stuff
      choice(
        // IntentumDiff patch: RETURN ends the statement. It took the `;` for itself, so the next
        // statement in the file needed a second one.
        alias($._function_return, $.function_body),
        seq(
          alias($.foreign_language, $.function_language),
          repeat($._function_setting),
          alias($._foreign_body, $.function_body),
          repeat($._function_setting),
        ),
        seq(
          $.function_body,
          repeat(
            $._function_setting,
          ),
        ),
      ),
    ),

    // IntentumDiff patch: a body in another language is text, not SQL.
    foreign_language: $ => seq(
      $.keyword_language,
      alias($.keyword_foreign_language, $.identifier),
    ),

    _foreign_body: $ => seq(
      $.keyword_as,
      alias($._literal_string, $.literal),
    ),

    _function_setting: $ => choice(
      $.function_language,
      $.function_volatility,
      $.function_leakproof,
      $.function_security,
      $.function_safety,
      $.function_strictness,
      $.function_cost,
      $.function_rows,
      $.function_support,
      $._column_comment,
      $.object_property,
    ),

    _function_return: $ => seq(
      $.keyword_return,
      $._expression,
    ),

    // Before `declare_variable`, which has no `;` of its own.
    function_declaration: $ => prec(1, seq(
      $.identifier,
      $._type,
      optional(
        seq(
          ':=',
          choice(
            wrapped_in_parenthesis($.statement),
            // TODO are there more possibilities here? We can't use `_expression` since
            // that includes subqueries
            $.literal,
          ),
        ),
      ),
      ';',
    )),

    _function_body_statement: $ => choice(
      $.statement,
      $._function_return,
    ),

    function_body: $ => choice(
      // IntentumDiff patch: a procedure with its body as SQL.
      seq(
        choice($.keyword_as, $.keyword_is),
        repeat($.function_declaration),
        $.block,
      ),
      seq(
        $.keyword_begin,
        $.keyword_atomic,
        repeat1(
          seq(
            $._function_body_statement,
            ';',
          ),
        ),
        $.keyword_end,
      ),
      seq(
        $.keyword_as,
        alias($._dollar_quoted_string_start_tag, $.dollar_quote),
        optional(
          seq(
            $.keyword_declare,
            repeat1(
              $.function_declaration,
            ),
          ),
        ),
        $.keyword_begin,
        repeat1(
          seq(
            $._function_body_statement,
            ';',
          ),
        ),
        $.keyword_end,
        optional(';'),
        alias($._dollar_quoted_string_end_tag, $.dollar_quote),
      ),
      seq(
        $.keyword_as,
        alias(
          choice(
            $._single_quote_string,
            $._double_quote_string,
          ),
          $.literal
        ),
      ),
      seq(
        $.keyword_as,
        alias($._dollar_quoted_string_start_tag, $.dollar_quote),
        $._function_body_statement,
        optional(';'),
        alias($._dollar_quoted_string_end_tag, $.dollar_quote),
      ),
    ),

    function_language: $ => seq(
      $.keyword_language,
      // TODO Maybe we should do different version of function_body_statement in
      // regard to the defined language to match either sql, plsql or
      // plpgsql. Currently the function_body_statement support only sql.  And
      // maybe for other language the function_body should be a string.
      $.identifier
    ),

    function_volatility: $ => choice(
      // IntentumDiff patch: Databricks, MySQL and BigQuery.
      seq(optional($.keyword_not), $.keyword_deterministic),
      $.keyword_immutable,
      $.keyword_stable,
      $.keyword_volatile,
    ),

    function_leakproof: $ => seq(
      optional($.keyword_not),
      $.keyword_leakproof,
    ),

    function_security: $ => seq(
      optional($.keyword_external),
      $.keyword_security,
      choice($.keyword_invoker, $.keyword_definer),
    ),

    function_safety: $ => seq(
      $.keyword_parallel,
      choice(
        $.keyword_safe,
        $.keyword_unsafe,
        $.keyword_restricted,
      ),
    ),

    function_strictness: $ => choice(
      seq(
        choice(
          $.keyword_called,
          seq(
            $.keyword_returns,
            $.keyword_null,
          ),
        ),
        $.keyword_on,
        $.keyword_null,
        $.keyword_input,
      ),
      $.keyword_strict,
    ),

    function_cost: $ => seq(
      $.keyword_cost,
      $._natural_number,
    ),

    function_rows: $ => seq(
      $.keyword_rows,
      $._natural_number,
    ),

    function_support: $ => seq(
      $.keyword_support,
      alias($._literal_string, $.literal),
    ),

    _operator_class: $ => seq(
      field("opclass", $.identifier),
      optional(
        field("opclass_parameters", wrapped_in_parenthesis(comma_list($.term)))
      )
    ),

    _index_field: $ => seq(
      choice(
        field("expression", wrapped_in_parenthesis($._expression)),
        field("function", $.invocation),
        field("column", $._column),
      ),
      optional(seq($.keyword_collate, $.identifier)),
      optional($._operator_class),
      optional($.direction),
      optional(
        seq(
          $.keyword_nulls,
          choice(
            $.keyword_first,
            $.keyword_last
          )
        )
      ),
    ),

    index_fields: $ => wrapped_in_parenthesis(comma_list(alias($._index_field, $.field))),

    create_index: $ => seq(
      $.keyword_create,
      optional($.keyword_unique),
      $.keyword_index,
      optional($.keyword_concurrently),
      optional(
        seq(
          optional($._if_not_exists),
          field("column", $._column),
        ),
      ),
      $.keyword_on,
      optional($.keyword_only),
      seq(
        $.object_reference,
        optional(
          seq(
            $.keyword_using,
            choice(
              $.keyword_btree,
              $.keyword_hash,
              $.keyword_gist,
              $.keyword_spgist,
              $.keyword_gin,
              $.keyword_brin
            ),
          ),
        ),
        $.index_fields
      ),
      optional(
        $.where,
      ),
    ),

    create_schema: $ => prec.left(seq(
      $.keyword_create,
      $.keyword_schema,
      choice(
        seq(
          optional($._if_not_exists),
          $.identifier,
          optional(seq($.keyword_authorization, $.identifier)),
          // IntentumDiff patch: `s` in a catalog or database, and a comment.
          optional(seq('.', $.identifier)),
          optional($._column_comment),
        ),
        seq(
          $.keyword_authorization,
          $.identifier,
        ),
      ),
    )),

    _with_settings: $ => seq(
          field('name', $.identifier),
          optional('='),
          field('value', choice($.identifier, alias($._single_quote_string, $.literal))),
    ),

    create_database: $ => seq(
      $.keyword_create,
      $.keyword_database,
      optional($._if_not_exists),
      $.identifier,
      optional($.keyword_with),
      repeat(
        $._with_settings
      ),
    ),

    create_role: $ => seq(
      $.keyword_create,
      choice(
        $.keyword_user,
        $.keyword_role,
        $.keyword_group,
      ),
      $.identifier,
      optional($.keyword_with),
      repeat(
        choice(
          $._user_access_role_config,
          $._role_options,
        ),
      ),
    ),

    _role_options: $ => choice(
      field("option", $.identifier),
      seq(
        $.keyword_valid,
        $.keyword_until,
        field("valid_until", alias($._literal_string, $.literal))
      ),
      seq(
        $.keyword_connection,
        $.keyword_limit,
        field("connection_limit", alias($._integer, $.literal))
      ),
      seq(
        optional($.keyword_encrypted),
        $.keyword_password,
        choice(
          field("password", alias($._literal_string, $.literal)),
          $.keyword_null,
        ),
      ),
    ),

    _user_access_role_config: $ => seq(
      choice(
        seq(optional($.keyword_in), $.keyword_role),
        seq($.keyword_in, $.keyword_group),
        $.keyword_admin,
        $.keyword_user,
      ),
      comma_list($.identifier, true),
    ),

    create_sequence: $ => seq(
      $.keyword_create,
      optional(
        choice(
          choice($.keyword_temporary, $.keyword_temp),
          $.keyword_unlogged,
        )
      ),
      $.keyword_sequence,
      optional($._if_not_exists),
      $.object_reference,
      repeat(
        choice(
          seq($.keyword_as, $._type),
          seq($.keyword_increment, optional($.keyword_by), field("increment", alias($._integer, $.literal))),
          seq($.keyword_minvalue, choice($.literal, seq($.keyword_no, $.keyword_minvalue))),
          seq($.keyword_no, $.keyword_minvalue),
          seq($.keyword_maxvalue, choice($.literal, seq($.keyword_no, $.keyword_maxvalue))),
          seq($.keyword_no, $.keyword_maxvalue),
          seq($.keyword_start, optional($.keyword_with), field("start", alias($._integer, $.literal))),
          seq($.keyword_cache, field("cache", alias($._integer, $.literal))),
          seq(optional($.keyword_no), $.keyword_cycle),
          seq($.keyword_owned, $.keyword_by, choice($.keyword_none, $.object_reference)),
        )
      ),
    ),

    create_extension: $ => seq(
      $.keyword_create,
      $.keyword_extension,
      optional($._if_not_exists),
      $.identifier,
      optional($.keyword_with),
      optional(seq($.keyword_schema, $.identifier)),
      optional(seq($.keyword_version, choice($.identifier, alias($._literal_string, $.literal)))),
      optional($.keyword_cascade),
    ),

    create_trigger: $ => seq(
      $.keyword_create,
      optional($._or_replace),
      // mariadb
      optional(seq($.keyword_definer, '=', $.identifier)),
      optional($.keyword_constraint),
      // sqlite
      optional($._temporary),
      $.keyword_trigger,
      // sqlite/mariadb
      optional($._if_not_exists),
      $.object_reference,
      choice(
        $.keyword_before,
        $.keyword_after,
        seq($.keyword_instead, $.keyword_of),
      ),
      $._create_trigger_event,
      repeat(seq($.keyword_or, $._create_trigger_event)),
      $.keyword_on,
      $.object_reference,
      repeat(
        choice(
          seq($.keyword_from, $.object_reference),
          choice(
            seq($.keyword_not, $.keyword_deferrable),
            $.keyword_deferrable,
            seq($.keyword_initially, $.keyword_immediate),
            seq($.keyword_initially, $.keyword_deferred),
          ),
          seq($.keyword_referencing, choice($.keyword_old, $.keyword_new), $.keyword_table, optional($.keyword_as), $.identifier),
          seq(
            $.keyword_for,
            optional($.keyword_each),
            choice($.keyword_row, $.keyword_statement),
            // mariadb
            optional(seq(choice($.keyword_follows, $.keyword_precedes), $.identifier)),
          ),
          seq($.keyword_when, wrapped_in_parenthesis($._expression)),
        ),
      ),
      $.keyword_execute,
      choice($.keyword_function, $.keyword_procedure),
      $.object_reference,
      paren_list(field('parameter', $.term)),
    ),

    _create_trigger_event: $ => choice(
      $.keyword_insert,
      seq(
        $.keyword_update,
        optional(
          seq(
            $.keyword_of,
            comma_list($.identifier, true),
          ),
        ),
      ),
      $.keyword_delete,
      $.keyword_truncate,
    ),

    create_type: $ => seq(
      $.keyword_create,
      $.keyword_type,
      $.object_reference,
      optional(
        seq(
          choice(
            seq(
              $.keyword_as,
              $.column_definitions,
              optional(seq($.keyword_collate, $.identifier))
            ),
            seq(
              $.keyword_as,
              $.keyword_enum,
              $.enum_elements,
            ),
            seq(
              optional(
                seq(
                  $.keyword_as,
                  $.keyword_range,
                )
              ),
              paren_list(
                $._with_settings
              ),
            ),
          ),
        ),
      ),
    ),

    // IntentumDiff patch: PostgreSQL CREATE DOMAIN.
    create_domain: $ => seq(
      $.keyword_create,
      $.keyword_domain,
      $.object_reference,
      optional($.keyword_as),
      field('type', $._type),
      repeat($._domain_constraint),
    ),

    _domain_constraint: $ => choice(
      seq($.keyword_collate, $.identifier),
      $._default_expression,
      seq(
        optional(seq($.keyword_constraint, $.identifier)),
        choice(
          $.keyword_null,
          $._not_null,
          seq($.keyword_check, wrapped_in_parenthesis($._expression)),
        ),
      ),
    ),

    // IntentumDiff patch: PostgreSQL CREATE OPERATOR.
    create_operator: $ => seq(
      $.keyword_create,
      $.keyword_operator,
      $._operator_name,
      paren_list($.operator_setting, true),
    ),

    _operator_name: $ => choice(
      field('name', alias($._operator_symbol, $.identifier)),
      seq(
        field('schema', $.identifier),
        '.',
        field('name', alias($._operator_symbol, $.identifier)),
      ),
    ),

    _operator_symbol: _ => token(/[+\-*/<>=~!@#%^&|?]+/),

    operator_setting: $ => seq(
      field('name', $.identifier),
      optional(
        seq(
          '=',
          field('value', choice(
            $._type,
            $._operator_name,
            seq($.keyword_operator, '(', $._operator_name, ')'),
          )),
        ),
      ),
    ),

    enum_elements: $ => seq(
      paren_list(field("enum_element", alias($._literal_string, $.literal))),
    ),

    _alter_statement: $ => seq(
      choice(
        $.alter_table,
        $.alter_view,
        $.alter_schema,
        $.alter_type,
        $.alter_index,
        $.alter_database,
        $.alter_role,
        $.alter_sequence,
        $.alter_object,
      ),
    ),

    _rename_statement: $ => seq(
      $.keyword_rename,
      choice(
        $.keyword_table,
        $.keyword_tables,
      ),
      optional($._if_exists),
      $.object_reference,
      optional(
        choice(
          $.keyword_nowait,
          seq(
            $.keyword_wait,
            field('timeout', alias($._natural_number, $.literal))
          )
        )
      ),
      $.keyword_to,
      $.object_reference,
      repeat(
        seq(
          ',',
          $._rename_table_names,
        )
      ),
    ),

    _rename_table_names: $ => seq(
      $.object_reference,
      $.keyword_to,
      $.object_reference,
    ),

    alter_table: $ => seq(
      $.keyword_alter,
      $.keyword_table,
      optional($._if_exists),
      optional($.keyword_only),
      $.object_reference,
      choice(
        seq(
          $._alter_specifications,
          repeat(
            seq(
              ",",
              $._alter_specifications
            )
          )
        ),
      ),
    ),

    _alter_specifications: $ => choice(
      $.add_column,
      $.add_constraint,
      $.drop_constraint,
      $.alter_column,
      $.modify_column,
      $.change_column,
      $.drop_column,
      $.rename_object,
      $.rename_column,
      $.set_schema,
      $.change_ownership,
      // IntentumDiff patch: Databricks, Spark and Snowflake.
      $.cluster_by,
      $.add_columns,
      $.change_partition,
      $.set_properties,
    ),

    add_columns: $ => seq(
      $.keyword_add,
      $.keyword_columns,
      '(',
      comma_list(seq($.column_definition, optional($.column_position)), true),
      ')',
    ),

    change_partition: $ => seq(
      choice(
        seq($.keyword_add, optional($._if_not_exists)),
        seq($.keyword_drop, optional($._if_exists)),
      ),
      $.keyword_partition,
      paren_list($._key_value_pair, true),
      optional($.storage_location),
    ),

    set_properties: $ => prec.right(choice(
      seq($.keyword_set, $.keyword_tblproperties, paren_list($.table_property, true)),
      seq(
        $.keyword_unset,
        $.keyword_tblproperties,
        optional($._if_exists),
        paren_list(alias($._literal_string, $.literal), true),
      ),
      seq($.keyword_set, $.object_property, repeat(seq(optional(','), $.object_property))),
      seq($.keyword_unset, $.object_reference, repeat(seq(optional(','), $.object_reference))),
    )),

    // TODO: optional `keyword_add` is necessary to allow for chained alter statements in t-sql
    // maybe needs refactoring
    add_column: $ => seq(
      optional($.keyword_add),
      optional(
        $.keyword_column,
      ),
      optional($._if_not_exists),
      $.column_definition,
      optional($.column_position),
    ),

    add_constraint: $ => seq(
      $.keyword_add,
      optional($.keyword_constraint),
      $.identifier,
      $.constraint,
    ),

    drop_constraint: $ => seq(
      $.keyword_drop,
      $.keyword_constraint,
      optional($._if_exists),
      $.identifier,
      optional($._drop_behavior),
    ),

    alter_column: $ => seq(
      // TODO constraint management
      $.keyword_alter,
      optional(
        $.keyword_column,
      ),
      field('name', $.identifier),
      choice(
        seq(
          choice(
            $.keyword_set,
            $.keyword_drop,
          ),
          $.keyword_not,
          $.keyword_null,
        ),
        seq(
          optional(
            seq(
              $.keyword_set,
              $.keyword_data,
            ),
          ),
          $.keyword_type,
          field('type', $._type),
        ),
        seq(
          $.keyword_set,
          choice(
            seq(
              $.keyword_statistics,
              field('statistics', $._integer)
            ),
            seq(
              $.keyword_storage,
              choice(
                $.keyword_plain,
                $.keyword_external,
                $.keyword_extended,
                $.keyword_main,
                $.keyword_default,
              ),
            ),
            seq(
              $.keyword_compression,
              field('compression_method', $._identifier)
            ),
            seq(
              paren_list($._key_value_pair, true),
            ),
            seq(
              $.keyword_default,
              $._expression,
            ),
          )
        ),
        seq(
          $.keyword_drop,
          $.keyword_default,
        ),
        // IntentumDiff patch: Databricks and Spark.
        $._column_comment,
      ),
    ),

    modify_column: $ => seq(
      $.keyword_modify,
      optional(
        $.keyword_column,
      ),
      optional($._if_exists),
      $.column_definition,
      optional($.column_position),
    ),

    change_column: $ => seq(
      $.keyword_change,
      optional(
        $.keyword_column,
      ),
      optional($._if_exists),
      field('old_name', $.identifier),
      $.column_definition,
      optional($.column_position),
    ),

    column_position: $ => choice(
      $.keyword_first,
      seq(
        $.keyword_after,
        field('col_name', $.identifier),
      ),
    ),

    drop_column: $ => seq(
      $.keyword_drop,
      optional(
        $.keyword_column,
      ),
      optional($._if_exists),
      field('name', $.identifier),
      // IntentumDiff patch: DROP COLUMN a, b.
      repeat(seq(',', field('name', $.identifier))),
    ),

    rename_column: $ => seq(
      $.keyword_rename,
      optional(
        $.keyword_column,
      ),
      field('old_name', $.identifier),
      $.keyword_to,
      field('new_name', $.identifier),
    ),

    alter_view: $ => seq(
      $.keyword_alter,
      $.keyword_view,
      optional($._if_exists),
      $.object_reference,
      choice(
        // TODO Postgres allows a single "alter column" to set or drop default
        $.rename_object,
        $.rename_column,
        $.set_schema,
        $.change_ownership,
        // IntentumDiff patch: a new definition, or new properties.
        seq($.keyword_as, $.create_query),
        $.set_properties,
      ),
    ),

    // IntentumDiff patch: any other object, such as a session, a warehouse or a task.
    alter_object: $ => prec.right(seq(
      $.keyword_alter,
      repeat1($.object_reference),
      optional(seq($._if_exists, repeat1($.object_reference))),
      optional(choice($.set_properties, $.rename_object)),
    )),

    alter_schema: $ => seq(
      $.keyword_alter,
      $.keyword_schema,
      $.identifier,
      choice(
        $.keyword_rename,
        $.keyword_owner,
      ),
      $.keyword_to,
      $.identifier,
    ),

    alter_database: $ => seq(
      $.keyword_alter,
      $.keyword_database,
      $.identifier,
      optional($.keyword_with),
      choice(
        seq($.rename_object),
        seq($.change_ownership),
        seq(
          $.keyword_reset,
          choice(
            $.keyword_all,
            field("configuration_parameter", $.identifier)
          ),
        ),
        seq(
          $.keyword_set,
          choice(
            seq($.keyword_tablespace, $.identifier),
              $.set_configuration,
            ),
          ),
        ),
      ),

    alter_role: $ => seq(
      $.keyword_alter,
      choice(
        $.keyword_role,
        $.keyword_group,
        $.keyword_user,
      ),
      choice($.identifier, $.keyword_all),
      choice(
        $.rename_object,
        seq(optional($.keyword_with),repeat($._role_options)),
        seq(
          optional(seq($.keyword_in, $.keyword_database, $.identifier)),
          choice(
            seq(
              $.keyword_set,
              $.set_configuration,
            ),
            seq(
              $.keyword_reset,
              choice(
                $.keyword_all,
                field("option", $.identifier),
              )),
          ),
        )
      ),
    ),

    set_configuration: $ => seq(
      field("option", $.identifier),
      choice(
        seq($.keyword_from, $.keyword_current),
        seq(
          choice($.keyword_to, "="),
          choice(
            field("parameter", $.identifier),
            $.literal,
            $.keyword_default
          )
        )
      ),
    ),

    alter_index: $ => seq(
      $.keyword_alter,
      $.keyword_index,
      optional($._if_exists),
      $.identifier,
      choice(
        $.rename_object,
        seq(
          $.keyword_alter,
          optional($.keyword_column),
          alias($._natural_number, $.literal),
          $.keyword_set,
          $.keyword_statistics,
          alias($._natural_number, $.literal),
        ),
        seq($.keyword_reset, paren_list($.identifier)),
        seq(
          $.keyword_set,
          choice(
            seq($.keyword_tablespace, $.identifier),
            paren_list(seq($.identifier, '=', field("value", $.literal)))
          ),
        ),
      ),
    ),

    alter_sequence: $ => seq(
      $.keyword_alter,
      $.keyword_sequence,
      optional($._if_exists),
      $.object_reference,
      choice(
        repeat1(
          choice(
            seq($.keyword_as, $._type),
            seq($.keyword_increment, optional($.keyword_by), $.literal),
            seq($.keyword_minvalue, choice($.literal, seq($.keyword_no, $.keyword_minvalue))),
            seq($.keyword_maxvalue, choice($.literal, seq($.keyword_no, $.keyword_maxvalue))),
            seq($.keyword_start, optional($.keyword_with), field("start", alias($._integer, $.literal))),
            seq($.keyword_restart, optional($.keyword_with), field("restart", alias($._integer, $.literal))),
            seq($.keyword_cache, field("cache", alias($._integer, $.literal))),
            seq(optional($.keyword_no), $.keyword_cycle),
            seq($.keyword_owned, $.keyword_by, choice($.keyword_none, $.object_reference)),
          ),
        ),
        $.rename_object,
        $.change_ownership,
        seq(
          $.keyword_set,
          choice(
            choice($.keyword_logged, $.keyword_unlogged),
            seq($.keyword_schema, $.identifier)
          ),
        ),
      ),
    ),

    alter_type: $ => seq(
      $.keyword_alter,
      $.keyword_type,
      $.identifier,
      choice(
        $.change_ownership,
        $.set_schema,
        $.rename_object,
        seq(
          $.keyword_rename,
          $.keyword_attribute,
          $.identifier,
          $.keyword_to,
          $.identifier,
          optional($._drop_behavior)
        ),
        seq(
          $.keyword_add,
          $.keyword_value,
          optional($._if_not_exists),
            alias($._single_quote_string,$.literal),
          optional(
            seq(
              choice($.keyword_before, $.keyword_after),
              alias($._single_quote_string,$.literal),
            )
          ),
        ),
        seq(
          $.keyword_rename,
          $.keyword_value,
          alias($._single_quote_string,$.literal),
          $.keyword_to,
          alias($._single_quote_string,$.literal),
        ),
        seq(
          choice(
            seq(
              $.keyword_add,
              $.keyword_attribute,
              $.identifier,
              $._type
            ),
            seq($.keyword_drop,
              $.keyword_attribute,
              optional($._if_exists),
              $.identifier),
            seq(
              $.keyword_alter,
              $.keyword_attribute,
              $.identifier,
              optional(seq($.keyword_set, $.keyword_data)),
              $.keyword_type,
              $._type
            ),
          ),
          optional(seq($.keyword_collate, $.identifier)),
          optional($._drop_behavior)
        )
      ),
    ),

    _drop_behavior: $ => choice(
      $.keyword_cascade,
      $.keyword_restrict,
    ),

    _drop_statement: $ => seq(
      choice(
        $.drop_table,
        $.drop_view,
        $.drop_index,
        $.drop_type,
        $.drop_schema,
        $.drop_database,
        $.drop_role,
        $.drop_sequence,
        $.drop_extension,
        $.drop_function,
        $.drop_object,
      ),
    ),

    drop_table: $ => seq(
      $.keyword_drop,
      $.keyword_table,
      optional($._if_exists),
      comma_list($.object_reference, true),
      optional($._drop_behavior),
    ),

    // IntentumDiff patch: any other object, such as a stage, a volume or a task.
    drop_object: $ => prec.right(seq(
      $.keyword_drop,
      repeat1($.object_reference),
      optional(seq($._if_exists, $.object_reference)),
      optional($.type_list),
      optional($._drop_behavior),
    )),

    drop_view: $ => seq(
      $.keyword_drop,
      optional($.keyword_materialized),
      $.keyword_view,
      optional($._if_exists),
      comma_list($.object_reference, true),
      optional($._drop_behavior),
    ),

    drop_schema: $ => seq(
      $.keyword_drop,
      $.keyword_schema,
      optional($._if_exists),
      $.identifier,
      optional($._drop_behavior)
    ),

    drop_database: $ => seq(
      $.keyword_drop,
      $.keyword_database,
      optional($._if_exists),
      $.identifier,
      optional($.keyword_with),
      optional($.keyword_force),
    ),

    drop_role: $ => seq(
      $.keyword_drop,
      choice(
        $.keyword_group,
        $.keyword_role,
        $.keyword_user,
      ),
      optional($._if_exists),
      $.identifier,
    ),

    drop_type: $ => seq(
      $.keyword_drop,
      $.keyword_type,
      optional($._if_exists),
      $.object_reference,
      optional($._drop_behavior),
    ),

    drop_sequence: $ => seq(
      $.keyword_drop,
      $.keyword_sequence,
      optional($._if_exists),
      $.object_reference,
      optional($._drop_behavior),
    ),

    drop_index: $ => seq(
      $.keyword_drop,
      $.keyword_index,
      optional($.keyword_concurrently),
      optional($._if_exists),
      field("name", $.identifier),
      optional($._drop_behavior),
      optional(
        seq(
            $.keyword_on,
            $.object_reference,
        ),
      ),
    ),

    drop_extension: $ => seq(
      $.keyword_drop,
      $.keyword_extension,
      optional($._if_exists),
      comma_list($.identifier, true),
      optional(choice($.keyword_cascade, $.keyword_restrict)),
    ),

    drop_function: $ => seq(
      $.keyword_drop,
      $.keyword_function,
      optional($._if_exists),
      $.object_reference,
      optional($.type_list),
      optional($._drop_behavior),
    ),

    rename_object: $ => seq(
      $.keyword_rename,
      $.keyword_to,
      $.object_reference,
    ),

    set_schema: $ => seq(
      $.keyword_set,
      $.keyword_schema,
      field('schema', $.identifier),
    ),

    change_ownership: $ => seq(
      $.keyword_owner,
      $.keyword_to,
      $.identifier,
    ),

    object_id: $ => seq(
      $.keyword_object_id,
      wrapped_in_parenthesis(
        seq(
          alias($._literal_string, $.literal),
          optional(
            seq(
              ',',
              alias($._literal_string, $.literal),
            ),
          ),
        ),
      ),
    ),

    object_reference: $ => choice(
      seq(
        field('database', $.identifier),
        '.',
        field('schema', $.identifier),
        '.',
        field('name', $.identifier),
      ),
      seq(
        field('schema', $.identifier),
        '.',
        field('name', $.identifier),
      ),
      field('name', $.identifier),
    ),

    _copy_statement: $ => seq(
      $.keyword_copy,
      $.object_reference,
      $._column_list,
      $.keyword_from,
      choice(
        $.keyword_stdin,
        alias($._literal_string, "filename"),
        seq($.keyword_program, alias($._literal_string, "command")),
      ),
      optional($.keyword_with),
      wrapped_in_parenthesis(
        repeat1(
          choice(
            seq(
              $.keyword_format,
              choice(
                $.keyword_csv,
                $.keyword_binary,
                $.keyword_text,
              ),
            ),
            seq(
              $.keyword_freeze,
              choice(
                $.keyword_true,
                $.keyword_false
              )
            ),
            seq(
              $.keyword_header,
              choice(
                $.keyword_true,
                $.keyword_false,
                $.keyword_match
              ),
            ),
            seq(
              choice(
                $.keyword_delimiter,
                $.keyword_null,
                $.keyword_default,
                $.keyword_escape,
                $.keyword_quote,
                $.keyword_encoding,
              ),
              alias($._literal_string, $.identifier)
            ),
            seq(
              choice(
                $.keyword_force_null,
                $.keyword_force_not_null,
                $.keyword_force_quote,
              ),
              $._column_list
            ),
          ),
        ),
      ),
      optional($.where),
    ),

    // IntentumDiff patch: Databricks and Snowflake COPY INTO.
    copy_into: $ => seq(
      $.keyword_copy,
      $.keyword_into,
      field('target', $._copy_location),
      optional(alias($._column_list, $.list)),
      $.keyword_from,
      field('source', choice($._copy_location, $.subquery)),
      repeat($.copy_option),
    ),

    _copy_location: $ => choice(
      $.object_reference,
      alias($._literal_string, $.literal),
      alias($._stage, $.object_reference),
    ),

    // A Snowflake stage, such as @my_stage/path or @~/staged or @%table
    _stage_path: _ => token(prec(1, /@([%~]|[A-Za-z0-9_.$"\-]+\/)[A-Za-z0-9_~%.\/$="\-]*/)),
    _stage: _ => token(prec(1, /@[A-Za-z0-9_~%.\/$="\-]+/)),

    copy_option: $ => prec.right(seq(
      field('name', $.identifier),
      choice(
        seq('=', field('value', choice(alias($._option_literal, $.literal), $.object_reference, $.copy_option_list))),
        $.copy_option_list,
      ),
    )),

    _nested_copy_option: $ => seq(
      field('name', choice($.identifier, alias($._literal_string, $.literal))),
      '=',
      field('value', choice(alias($._option_literal, $.literal), $.object_reference, $.copy_option_list)),
    ),

    copy_option_list: $ => seq(
      '(',
      repeat(choice(alias($._nested_copy_option, $.copy_option), alias($._option_literal, $.literal), ',')),
      ')',
    ),

    _insert_statement: $ => seq(
      $.insert,
      optional($.returning),
    ),

    insert: $ => seq(
      choice(
        $.keyword_insert,
        $.keyword_replace
      ),
      optional(
        choice(
          $.keyword_low_priority,
          $.keyword_delayed,
          $.keyword_high_priority,
        ),
      ),
      optional($.keyword_ignore),
      optional(
        choice(
          $.keyword_into,
          $.keyword_overwrite, // Spark SQL
        ),
      ),
      choice(
        seq(optional($.keyword_table), $.object_reference), // IntentumDiff patch: Spark SQL
        // A table of the name `table`.
        alias($._table_name, $.object_reference),
      ),
      optional($.table_partition), // Spark SQL
      // IntentumDiff patch: Delta Lake.
      optional(seq(
        $.keyword_replace,
        choice($.where, seq($.keyword_using, alias($._column_list, $.list))),
      )),
      optional(
        seq(
          $.keyword_as,
          field('alias', $.identifier)
        ),
      ),
      // TODO we need a test for `insert...set`
      choice(
        $._insert_values,
        $._set_values,
      ),
      optional(
        choice(
          $._on_conflict,
          $._on_duplicate_key_update,
        ),
      ),
    ),

    _table_name: $ => field('name', alias($.keyword_table, $.identifier)),

    _on_conflict: $ => seq(
      $.keyword_on,
      $.keyword_conflict,
      // IntentumDiff patch: what conflicts, in Postgres, SQLite and DuckDB.
      optional(choice(
        $.list,
        seq($.keyword_on, $.keyword_constraint, $.identifier),
      )),
      seq(
        $.keyword_do,
        choice(
          $.keyword_nothing,
          seq(
            $.keyword_update,
            $._set_values,
            optional($.where),
          ),
        ),
      ),
    ),

    _on_duplicate_key_update: $ => seq(
      $.keyword_on,
      $.keyword_duplicate,
      $.keyword_key,
      $.keyword_update,
      $.assignment_list,
    ),

    assignment_list: $ => seq(
      $.assignment,
      repeat(seq(',', $.assignment)),
    ),

    // Before `values`, which is a query of its own elsewhere.
    _insert_values: $ => prec.right(1, seq(
      optional(alias($._column_list, $.list)),
      choice(
        seq(
          $.keyword_values,
          comma_list($.list, true),
        ),
        $._dml_read,
      ),
    )),

    _set_values: $ => seq(
      $.keyword_set,
      comma_list($.assignment, true),
    ),


    _column_list: $ => paren_list(alias($._column, $.column), true),
    _column: $ => choice(
      $.identifier,
      alias($._literal_string, $.literal),
    ),

    _update_statement: $ => seq(
      $.update,
      optional($.returning),
    ),

    _merge_statement: $=> seq(
      $.keyword_merge,
      optional(seq($.keyword_with, $.keyword_schema, $.keyword_evolution)),
      $.keyword_into,
      $.object_reference,
      optional($._alias),
      $.keyword_using,
      choice(
        $.subquery,
        $.object_reference
      ),
      optional($._alias),
      $.keyword_on,
      optional_parenthesis(field("predicate", $._expression)),
      repeat1($.when_clause)
    ),

    when_clause: $ => seq(
      $.keyword_when,
      optional($.keyword_not),
      $.keyword_matched,
      // IntentumDiff patch: Databricks, Spark, BigQuery and Postgres.
      optional(seq($.keyword_by, choice($.keyword_source, $.keyword_target))),
      optional(
        seq(
          $.keyword_and,
          optional_parenthesis(field("predicate", $._expression))
        )
      ),
      $.keyword_then,
      choice(
        $.keyword_delete,
        seq(
          $.keyword_update,
          choice($._set_values, seq($.keyword_set, $.all_fields)),
        ),
        seq(
          $.keyword_insert,
          choice($._insert_values, $.all_fields),
        ),
        seq($.keyword_do, $.keyword_nothing),
        optional($.where)
      )
    ),

    _optimize_statement: $ => choice(
      $._compute_stats,
      $._vacuum_table,
      $._optimize_table,
    ),

    // Compute stats for Impala and Hive
    _compute_stats: $ => choice(
      // Hive
      seq(
        $.keyword_analyze,
        $.keyword_table,
        $.object_reference,
        optional($._partition_spec),
        $.keyword_compute,
        optional($.identifier), // IntentumDiff patch: DELTA
        $.keyword_statistics,
        optional(
          seq(
            $.keyword_for,
            optional($.keyword_all),
            $.keyword_columns,
            optional(comma_list($.identifier, true)),
          )
        ),
        optional(
          seq(
            $.keyword_cache,
            $.keyword_metadata
          )
        ),
        optional($.keyword_noscan),
      ),
      // Impala
      seq(
        $.keyword_compute,
        optional(
          $.keyword_incremental,
        ),
        $.keyword_stats,
        $.object_reference,
        optional(
          choice(
            paren_list(repeat1($.field)),
            $._partition_spec,
          )
        )
      ),
    ),

    _optimize_table: $ => choice(
      // Athena/Iceberg
      seq(
        $.keyword_optimize,
        $.object_reference,
        $.keyword_rewrite,
        $.keyword_data,
        $.keyword_using,
        $.keyword_bin_pack,
        optional(
          $.where,
        )
      ),
      // MariaDB Optimize
      seq(
        $.keyword_optimize,
        optional(
          choice(
            $.keyword_local,
            //$.keyword_no_write_to_binlog,
          )
        ),
        $.keyword_table,
        $.object_reference,
        repeat(seq(',', $.object_reference)),
      ),
      // IntentumDiff patch: Delta Lake
      seq(
        $.keyword_optimize,
        $.object_reference,
        optional($.keyword_full),
        optional($.where),
        optional($.zorder_by),
      ),
    ),

    zorder_by: $ => seq(
      $.keyword_zorder,
      $.keyword_by,
      choice(
        paren_list(alias($._qualified_field, $.field), true),
        comma_list(alias($._qualified_field, $.field), true),
      ),
    ),

    _vacuum_table: $ => seq(
      $.keyword_vacuum,
      optional($._vacuum_option),
      $.object_reference,
      optional(
        paren_list($.field)
      ),
      // IntentumDiff patch: Delta Lake.
      optional(seq(
        $.keyword_retain, alias($._natural_number, $.literal), $.keyword_hours,
      )),
      optional(seq($.keyword_dry, $.keyword_run)),
    ),

    _vacuum_option: $ => choice(
      seq($.keyword_full, optional(choice($.keyword_true, $.keyword_false))),
      seq($.keyword_parallel, optional(choice($.keyword_true, $.keyword_false))),
      seq($.keyword_analyze, optional(choice($.keyword_true, $.keyword_false))),
      // seq($.keyword_freeze, choice($.keyword_true, $.keyword_false)),
      // seq($.keyword_skip_locked, choice($.keyword_true, $.keyword_false)),
      // seq($.keyword_truncate, choice($.keyword_true, $.keyword_false)),
      // seq($.keyword_disable_page_skipping, choice($.keyword_true, $.keyword_false)),
      // seq($.keyword_process_toast, choice($.keyword_true, $.keyword_false)),
      // seq($.keyword_index_cleanup, choice($.keyword_auto, $.keyword_on, $.keyword_off)),
    ),

    // TODO: this does not account for partitions specs like
    // (partcol1='2022-01-01', hr=11)
    // the second argument is not a $.table_option
    _partition_spec: $ => seq(
      $.keyword_partition,
      paren_list($.table_option, true),
    ),

    update: $ => seq(
      $.keyword_update,
      optional($.keyword_only),
      choice(
        $._mysql_update_statement,
        $._postgres_update_statement,
      ),
    ),

    _mysql_update_statement: $ => prec(0,
      seq(
        comma_list($.relation, true),
        repeat($.join),
        $._set_values,
        optional($.where),
      ),
    ),

    _postgres_update_statement: $ => prec(1,
      seq(
        $.relation,
        $._set_values,
        optional($.from),
      ),
    ),

    storage_location: $ => prec.right(
        seq(
            $.keyword_location,
            field('path', alias($._literal_string, $.literal)),
            optional(
                seq(
                    $.keyword_cached,
                    $.keyword_in,
                    field('pool', alias($._literal_string, $.literal)),
                    optional(
                        choice(
                            $.keyword_uncached,
                            seq(
                                $.keyword_with,
                                $.keyword_replication,
                                '=',
                                field('value', alias($._natural_number, $.literal)),
                            ),
                        ),
                    ),
                )
            )
        ),
    ),

    row_format: $ => seq(
        $.keyword_row,
        $.keyword_format,
        $.keyword_delimited,
        optional(
            seq(
                $.keyword_fields,
                $.keyword_terminated,
                $.keyword_by,
                field('fields_terminated_char', alias($._literal_string, $.literal)),
                optional(
                    seq(
                        $.keyword_escaped,
                        $.keyword_by,
                        field('escaped_char', alias($._literal_string, $.literal)),
                    )
                )
            )
        ),
        optional(
            seq(
                $.keyword_lines,
                $.keyword_terminated,
                $.keyword_by,
                field('row_terminated_char', alias($._literal_string, $.literal)),
            )
        )
    ),

    table_sort: $ => seq(
        $.keyword_sort,
        $.keyword_by,
        paren_list($.identifier, true),
    ),

    table_partition: $ => seq(
      choice(
        // Postgres/MySQL style
        seq(
          $.keyword_partition,
          $.keyword_by,
          choice(
            $.keyword_range,
            $.keyword_hash,
          )
        ),
        // Hive style
        seq(
          $.keyword_partitioned,
          $.keyword_by,
        ),
        // Spark SQL
        $.keyword_partition,
      ),
      choice(
        paren_list($.identifier),// postgres & Impala (CTAS)
        $.column_definitions, // impala/hive external tables
        // IntentumDiff patch: a partition may have no value: PARTITION (a = '1', b)
        seq('(', $._key_value_pair, repeat(seq(',', choice($._key_value_pair, $.identifier))), ')'), // Spark SQL
      )
    ),

    // IntentumDiff patch: any value, not only text.

    _key_value_pair: $ => seq(
      field('key',$.identifier),
      '=',
      field('value', choice(
        alias($._option_literal, $.literal),
        $.parameter,
        $.invocation,
      )),
    ),

    stored_as: $ => seq(
        $.keyword_stored,
        $.keyword_as,
        choice(
            $.keyword_parquet,
            $.keyword_csv,
            $.keyword_sequencefile,
            $.keyword_textfile,
            $.keyword_rcfile,
            $.keyword_orc,
            $.keyword_avro,
            $.keyword_jsonfile,
        ),
    ),

    assignment: $ => seq(
      field('left',
        alias(
          $._qualified_field,
          $.field,
        ),
      ),
      '=',
      field('right', $._expression),
    ),

    table_option: $ => choice(
      seq($.keyword_default, $.keyword_character, $.keyword_set, $.identifier),
      seq($.keyword_collate, $.identifier),
      field('name', $.keyword_default),
      seq(
        field('name', choice($.keyword_engine, $.identifier, $._literal_string)),
        '=',
        field('value', choice($.identifier, $._literal_string)),
      ),
    ),

    column_definitions: $ => seq(
      '(',
      comma_list($.column_definition, true),
      optional($.constraints),
      ')',
    ),

    column_definition: $ => seq(
      field('name', $._column),
      field('type', $._type),
      repeat($._column_constraint),
    ),

    _column_comment: $ => seq(
      $.keyword_comment,
      alias($._literal_string, $.literal)
    ),

    _column_constraint: $ => prec.left(choice(
      choice(
        $.keyword_null,
        $._not_null,
      ),
      seq(
        $.keyword_references,
        $.object_reference,
        optional(paren_list($.identifier, true)),
        repeat(
          seq(
            $.keyword_on,
            choice($.keyword_delete, $.keyword_update),
            choice(
              seq($.keyword_no, $.keyword_action),
              $.keyword_restrict,
              $.keyword_cascade,
              seq(
                $.keyword_set,
                choice($.keyword_null, $.keyword_default),
                  optional(paren_list($.identifier, true))
              ),
            ),
          ),
        ),
      ),
      $._default_expression,
      $._primary_key,
      $.keyword_auto_increment,
      // IntentumDiff patch: Snowflake and T-SQL.
      seq(
        choice($.keyword_autoincrement, $.keyword_identity),
        optional(paren_list(alias($._integer, $.literal), true)),
        optional(seq(
          $.keyword_start, alias($._integer, $.literal),
          optional(seq($.keyword_increment, alias($._integer, $.literal))),
        )),
      ),
      $.identity_column,
      $.direction,
      $._column_comment,
      seq($.keyword_collate, $.identifier),
      $._check_constraint,
      seq($.keyword_constraint, field('constraint_name', $._constraint_name), $._check_constraint),
      seq(
        optional(seq($.keyword_generated, $.keyword_always)),
        $.keyword_as,
        $._expression,
      ),
      choice(
        $.keyword_stored,
        $.keyword_virtual,
      ),
      $.keyword_unique
    )),

    // IntentumDiff patch: GENERATED { ALWAYS | BY DEFAULT } AS IDENTITY [(options)].
    identity_column: $ => prec.right(seq(
      $.keyword_generated,
      choice($.keyword_always, seq($.keyword_by, $.keyword_default)),
      $.keyword_as,
      $.keyword_identity,
      optional(wrapped_in_parenthesis(repeat1(choice(
        seq($.keyword_start, optional($.keyword_with), alias($._integer, $.literal)),
        seq($.keyword_increment, optional($.keyword_by), alias($._integer, $.literal)),
        seq(choice($.keyword_minvalue, $.keyword_maxvalue), alias($._integer, $.literal)),
        seq(optional($.keyword_no), $.keyword_cycle),
        ',',
      )))),
    )),

    _check_constraint: $ => seq(
      $.keyword_check,
      wrapped_in_parenthesis($._expression)
    ),

    _default_expression: $ => seq(
      $.keyword_default,
      optional_parenthesis($._inner_default_expression),
    ),
    // IntentumDiff patch: prec(1), as in _expression, so that `DEFAULT 0 NOT NULL` is not decided
    // at NOT, which could also start `0 NOT IN (...)`.
    _inner_default_expression: $ => prec(1, choice(
        $.literal,
        $.list,
        $.cast,
        $.binary_expression,
        $.unary_expression,
        $.array,
        $.invocation,
        $.keyword_current_timestamp,
        alias($.implicit_cast, $.cast),
    )),

    constraints: $ => seq(
      ',',
      $.constraint,
      repeat(
        seq(',', $.constraint),
      ),
    ),

    constraint: $ => choice(
      $._constraint_literal,
      $._key_constraint,
      $._primary_key_constraint,
      $._check_constraint
    ),

    // SQLite also takes the name in single quotes.
    _constraint_name: $ => choice(
      $.identifier,
      alias($._single_quote_string, $.literal),
    ),

    _constraint_literal: $ => seq(
      $.keyword_constraint,
      field('name', $._constraint_name),
      choice(
        seq(
          $._primary_key,
          $.ordered_columns,
        ),
        $._key_constraint,
        seq(
          $._check_constraint
        )
      )
    ),

    _primary_key_constraint: $ => seq(
      $._primary_key,
      $.ordered_columns,
    ),

    _key_constraint: $ => seq(
      choice(
        seq(
          $.keyword_unique,
          optional(
            choice(
              $.keyword_index,
              $.keyword_key,
              seq($.keyword_nulls, optional($.keyword_not), $.keyword_distinct),
            ),
          ),
        ),
        seq(optional($.keyword_foreign), $.keyword_key, optional($._if_not_exists)),
        $.keyword_index,
      ),
      optional(field('name', $.identifier)),
      $.ordered_columns,
      optional(
        seq(
          $.keyword_references,
          $.object_reference,
          optional(paren_list($.identifier, true)),
          repeat(
            seq(
              $.keyword_on,
              choice($.keyword_delete, $.keyword_update),
              choice(
                seq($.keyword_no, $.keyword_action),
                $.keyword_restrict,
                $.keyword_cascade,
                seq(
                  $.keyword_set,
                  choice($.keyword_null, $.keyword_default),
                    optional(paren_list($.identifier, true))
                ),
              ),
            ),
          ),
        ),
      ),
    ),

    ordered_columns: $ => paren_list(alias($.ordered_column, $.column), true),

    ordered_column: $ => seq(
      field('name', $._column),
      optional($.direction),
    ),

    all_fields: $ => seq(
      optional(
        seq(
          $.object_reference,
          '.',
        ),
      ),
      '*',
      // IntentumDiff patch: Spark, Databricks and BigQuery EXCEPT, Snowflake EXCLUDE.
      optional($.except_columns),
      optional($.replace_columns),
    ),

    replace_columns: $ => seq($.keyword_replace, paren_list($.term, true)),

    except_columns: $ => seq(
      choice($.keyword_except, $.keyword_exclude),
      paren_list(alias($._qualified_field, $.field), true),
    ),


    // IntentumDiff patch: also $name and :name. The colon is a token of its own, or `:b` in the
    // path `a:b` would be read as a parameter.
    parameter: $ => choice(
      /\?|(\$[A-Za-z0-9_]+)/,
      seq(':', $._identifier),
    ),

    case: $ => seq(
      $.keyword_case,
      choice(
        // simplified CASE x WHEN
        seq(
          $._expression,
          $.keyword_when,
          $._expression,
          $.keyword_then,
          $._expression,
          repeat(
            seq(
              $.keyword_when,
              $._expression,
              $.keyword_then,
              $._expression,
            )
          ),
        ),
        // standard CASE WHEN x, where x must be a predicate
        seq(
          $.keyword_when,
          $._expression,
          $.keyword_then,
          $._expression,
          repeat(
            seq(
              $.keyword_when,
              $._expression,
              $.keyword_then,
              $._expression,
            )
          ),
        ),
      ),
      optional(
        seq(
          $.keyword_else,
          $._expression,
        )
      ),
      $.keyword_end,
    ),

    field: $ => field('name', $.identifier),

    _qualified_field: $ => choice(
      seq(
        optional_parenthesis($.object_reference),
        '.',
        // IntentumDiff patch: t.$1, a column of a staged file in Snowflake.
        field('name', choice($.identifier, $.parameter)),
      ),
      field('name', $.identifier),
    ),

    implicit_cast: $ => seq(
      $._expression,
      '::',
      $._type,
    ),

    // IntentumDiff patch: {'key': value} in Snowflake and DuckDB.
    object_literal: $ => seq('{', optional($._object_items), '}'),
    _object_items: $ => seq(
      $._object_item,
      repeat(seq(',', $._object_item)),
    ),
    _object_item: $ => seq(
      field('key', choice(alias($._literal_string, $.literal), $.identifier)),
      ':',
      field('value', $._expression),
    ),

    // IntentumDiff patch: for clauses that rarely hold more. Each new place that takes any
    // _expression adds hundreds of states to the parser.
    _simple_value: $ => choice(
      $.literal,
      $.parameter,
      $.invocation,
      $.parenthesized_expression,
      alias($._qualified_field, $.field),
    ),

    // Postgres syntax for intervals
    // IntentumDiff patch: the unit, and amounts that are not text. The amount is a named node,
    // because unnamed tokens are not in the review tree.
    interval: $ => prec.right(seq(
      $.keyword_interval,
      choice(
        seq(alias($._literal_string, $.literal), optional($._interval_range)),
        seq($._interval_amount, $._interval_range),
      ),
      repeat(seq(
        choice(alias($._literal_string, $.literal), alias($._natural_number, $.literal)),
        $.interval_unit,
      )),
    )),

    _interval_amount: $ => choice(
      alias($._integer, $.literal),
      alias($._decimal_number, $.literal),
      alias($._qualified_field, $.field),
      $.parameter,
      $.parenthesized_expression,
    ),

    _interval_range: $ => prec.right(seq(
      $.interval_unit,
      optional(seq($.keyword_to, $.interval_unit)),
    )),

    cast: $ => seq(
      field('name', $.keyword_cast),
      '(',
      $._cast_body,
      ')',
    ),

    _cast_body: $ => seq(
      field('parameter', $._expression),
      $.keyword_as,
      $._type,
      optional(choice(
        seq($.keyword_collate, $.identifier),
        seq($.keyword_format, $._simple_value), // BigQuery and Teradata
      )),
    ),


    within_group: $ => seq(
      $.keyword_within,
      $.keyword_group,
      wrapped_in_parenthesis($.order_by),
    ),

    _null_treatment: $ => seq(
      choice($.keyword_ignore, $.keyword_respect),
      $.keyword_nulls,
    ),

    filter_expression : $ => seq(
      $.keyword_filter,
      wrapped_in_parenthesis($.where),
    ),

    // IntentumDiff patch: what is between brackets is a rule of its own, here and in the rules
    // below, with the closing bracket outside it. The parser then needs its states once, not
    // once for each place that an expression can stand. The tree is the same.
    _invocation_arguments: $ => choice(
      // default invocation
      comma_list(
        seq(
          optional($.keyword_distinct),
          field(
            'parameter',
            $.term,
          ),
          optional($._null_treatment),
          optional($.order_by)
        ),
        true,
      ),
      // https://dev.mysql.com/doc/refman/8.4/en/date-and-time-functions.html#function_extract
      seq(
        field(
          'unit',
          // IntentumDiff patch: SUBSTRING('abc' FROM 2) and TRIM(BOTH 'x' FROM a).
          choice($.object_reference, $.literal),
        ),
        $.keyword_from,
        $.term,
        // IntentumDiff patch: SUBSTRING(a FROM 2 FOR 1).
        optional(seq($.keyword_for, field('length', $._simple_value))),
      ),
      // _aggregate_function, e.g. group_concat
      seq(
        optional($.keyword_distinct),
        field('parameter', $.term),
        optional($.order_by),
        optional(seq(
          choice($.keyword_separator, ','),
          alias($._literal_string, $.literal)
        )),
        optional($.limit),
      ),
    ),

    invocation: $ => prec(1,
      seq(
        $.object_reference,
        '(',
        optional($._invocation_arguments),
        ')',
        optional($.within_group),
        optional(
          $.filter_expression
        )
      ),
    ),

    exists: $ => seq(
      $.keyword_exists,
      $.subquery,
    ),

    partition_by: $ => seq(
        $.keyword_partition,
        $.keyword_by,
        comma_list($._expression, true),
    ),

    frame_definition: $ => seq(
        choice(
          seq(
            $.keyword_unbounded,
            $.keyword_preceding,
          ),
          seq(
              field("start",
                choice(
                  $.interval,
                  $.identifier,
                  $.binary_expression,
                  alias($._literal_string, $.literal),
                  alias($._integer, $.literal)
                )
              ),
              $.keyword_preceding,
          ),
          $._current_row,
          seq(
              field("end",
                choice(
                  $.interval,
                  $.identifier,
                  $.binary_expression,
                  alias($._literal_string, $.literal),
                  alias($._integer, $.literal)
                )
              ),
              $.keyword_following,
          ),
          seq(
            $.keyword_unbounded,
            $.keyword_following,
          ),
        ),
    ),

    window_frame: $ => seq(
        choice(
            $.keyword_range,
            $.keyword_rows,
            $.keyword_groups,
        ),

        choice(
            seq(
                $.keyword_between,
                $.frame_definition,
                optional(
                  seq(
                    $.keyword_and,
                    $.frame_definition,
                  )
                )
            ),
            seq(
                $.frame_definition,
            )
        ),
        optional(
            choice(
                $._exclude_current_row,
                $._exclude_group,
                $._exclude_ties,
                $._exclude_no_others,
            ),
        ),
    ),

    window_clause: $ => seq(
        $.keyword_window,
        $._window_definition,
        repeat(seq(',', $._window_definition)),
    ),

    _window_definition: $ => seq(
        $.identifier,
        $.keyword_as,
        $.window_specification,
    ),

    window_specification: $ => seq('(', optional($._window_body), ')'),

    _window_body: $ => choice(
      // IntentumDiff patch: a window built on a named one.
      seq(
        field('base', $.identifier),
        optional($.partition_by),
        optional($.order_by),
        optional($.window_frame),
      ),
      seq($.partition_by, optional($.order_by), optional($.window_frame)),
      seq($.order_by, optional($.window_frame)),
      $.window_frame,
    ),

    qualify: $ => seq(
      $.keyword_qualify,
      field('predicate', $._expression),
    ),

    window_function: $ => seq(
        $.invocation,
        optional($._null_treatment),
        $.keyword_over,
        choice(
            $.identifier,
            $.window_specification,
        ),
    ),

    _alias: $ => seq(
      optional($.keyword_as),
      field('alias', choice($.identifier, alias($._soft_word, $.identifier))),
    ),

    // IntentumDiff patch: words that open a clause only together with the word after them.
    // On their own they are still ordinary aliases.
    _soft_word: $ => choice(
      $.keyword_at,
      $.keyword_before,
      $.keyword_escape,
      $.keyword_like,
    ),

    from: $ => prec.right(seq(
      $.keyword_from,
      optional(
        $.keyword_only,
      ),
      choice($.relation, alias($._lateral_relation, $.relation)),
      optional($.index_hint),
      repeat(
        choice(
          $.join,
          $.lateral_view,
          $.cross_join,
          $.lateral_join,
          $.lateral_cross_join,
          $.pivot,
          $.unpivot,
          // Further tables, also after a join: `FROM a JOIN b ON x, LATERAL FLATTEN(...)`.
          seq(
            ',',
            choice($.relation, alias($._lateral_relation, $.relation)),
            optional($.index_hint),
          ),
        ),
      ),
      optional($._after_from),
    )),

    // The clauses after FROM, each rule starting where the one before it stops. As one list of
    // optional clauses they are thousands of productions.
    // Straight after a table, OFFSET is still a name (`FROM t offset`), so only LIMIT, FETCH and
    // FOR can follow there.
    _after_from: $ => choice(
      seq($.where, optional($._after_where)),
      seq(choice($.group_by, $._having), optional($._after_group)),
      seq($.qualify, optional($.window_clause), optional($._after_window)),
      seq($.window_clause, optional($.qualify), optional($._after_window)),
      seq($.order_by, optional($._after_order)),
      seq($.limit, optional($.fetch), optional($.row_locking)),
      seq($.fetch, optional($.row_locking)),
      $.row_locking,
    ),
    _after_where: $ => choice(
      // IntentumDiff patch: HAVING is also valid without GROUP BY. Without this the
      // keyword was lexed as a table alias and the predicate fell into error recovery.
      seq(choice($.group_by, $._having), optional($._after_group)),
      $._after_group,
    ),
    _after_group: $ => choice(
      // IntentumDiff patch: QUALIFY filters on window functions, before or after WINDOW.
      seq($.qualify, optional($.window_clause), optional($._after_window)),
      seq($.window_clause, optional($.qualify), optional($._after_window)),
      $._after_window,
    ),
    _after_window: $ => choice(
      seq($.order_by, optional($._after_order)),
      $._after_order,
    ),
    _after_order: $ => choice(
      seq($._limit_clause, optional($.row_locking)),
      $.row_locking,
    ),

    // IntentumDiff patch: `FROM t, LATERAL FLATTEN(input => t.a) f`.
    _lateral_relation: $ => prec.right(seq(
      $.keyword_lateral,
      choice($.invocation, $.subquery),
      optional($._relation_alias),
    )),

    lateral_view: $ => prec.right(seq(
      $.keyword_lateral,
      $.keyword_view,
      optional($.keyword_outer),
      $.invocation,
      optional(field('alias', $.identifier)),
      optional(seq($.keyword_as, comma_list($.identifier, true))),
    )),


    row_locking: $ => prec.right(seq(
      $.keyword_for,
      choice($.keyword_update, $.keyword_share),
      optional(seq($.keyword_of, comma_list($.object_reference, true))),
      optional(choice($.keyword_nowait, seq($.keyword_skip, $.keyword_locked))),
    )),

    relation: $ => prec.right(
      seq(
        choice(
          $.subquery,
          $.invocation,
          seq($.object_reference, optional(choice(
            $.time_travel,
            alias($._point_in_time, $.time_travel),
            // `FROM t FOR UPDATE`: here, because FOR can also start `FOR VERSION AS OF`.
            $.row_locking,
          ))),
          wrapped_in_parenthesis($.values),
          $.values,
          // IntentumDiff patch: a file on a Snowflake stage. Without a path, `@name` is a table.
          seq(alias($._stage_path, $.object_reference), optional($.list)),
          // A table of the name `values`.
          alias($._values_name, $.object_reference),
        ),
        optional($._relation_alias),
        // IntentumDiff patch: these can follow a table and be named themselves.
        repeat(
          seq(
            choice($.tablesample, $.pivot, $.unpivot),
            optional($._relation_alias),
          ),
        ),
      ),
    ),

    _values_name: $ => field('name', alias($.keyword_values, $.identifier)),

    _relation_alias: $ => prec.right(
      choice(
        seq($._alias, optional(alias($._column_list, $.list))),
        // Words that open one of these clauses are still ordinary aliases without it.
        // QUALIFY is not one of them: `FROM t QUALIFY ...` would read it as an alias.
        field('alias', alias($._clause_word, $.identifier)),
        seq(
          field('alias', alias($._time_word, $.identifier)),
          optional(alias($._column_list, $.list)),
        ),
      ),
    ),

    _time_word: $ => choice($.keyword_version, $.keyword_timestamp),

    _clause_word: $ => choice(
      $.keyword_pivot,
      $.keyword_unpivot,
      $.keyword_tablesample,
      $.keyword_minus,
      $.keyword_sample,
    ),

    time_travel: $ => seq(
      optional($.keyword_for),
      choice($.keyword_version, $.keyword_timestamp),
      $.keyword_as,
      $.keyword_of,
      // Not any expression: that would add about 500 large states to the parser.
      field('value', choice(
        $.literal,
        $.parameter,
        $.invocation,
        $.cast,
        $.subquery,
        $.parenthesized_expression,
        alias($._qualified_field, $.field),
      )),
    ),

    // IntentumDiff patch: Snowflake `AT (OFFSET => -60)` and `BEFORE (STATEMENT => 'id')`.
    _point_in_time: $ => seq(
      choice($.keyword_at, $.keyword_before),
      '(',
      field('value', choice($.binary_expression, alias($.implicit_cast, $.cast))),
      ')',
    ),

    tablesample: $ => seq(
      choice($.keyword_tablesample, $.keyword_sample),
      optional(field('method', $.identifier)),
      '(',
      $._sample_size,
      ')',
      optional(seq(
        choice($.keyword_repeatable, $.keyword_seed),
        wrapped_in_parenthesis($.literal),
      )),
    ),

    _sample_size: $ => choice(
      seq($._expression, optional(choice($.keyword_percent, $.keyword_rows))),
      seq(
        $.keyword_bucket,
        $.literal,
        $.keyword_out,
        $.keyword_of,
        $.literal,
        optional(seq($.keyword_on, $._expression)),
      ),
    ),

    pivot: $ => seq($.keyword_pivot, '(', $._pivot_body, ')'),

    _pivot_body: $ => seq(
      comma_list($.term, true),
      $.keyword_for,
      field('column', $._pivot_column),
      $.keyword_in,
      field('values', choice(alias($._term_list, $.list), $.subquery)),
    ),

    unpivot: $ => seq(
      $.keyword_unpivot,
      optional(seq(choice($.keyword_include, $.keyword_exclude), $.keyword_nulls)),
      '(',
      $._unpivot_body,
      ')',
    ),

    _unpivot_body: $ => seq(
      field('value', $._pivot_column),
      $.keyword_for,
      field('name', alias($._qualified_field, $.field)),
      $.keyword_in,
      field('columns', alias($._term_list, $.list)),
    ),

    _pivot_column: $ => choice(
      alias($._qualified_field, $.field),
      alias($._field_list, $.list),
    ),

    _field_list: $ => paren_list(alias($._qualified_field, $.field), true),

    _term_list: $ => paren_list($.term, true),

    // IntentumDiff patch: `FROM t |> WHERE a > 1 |> SELECT b`.
    pipe_query: $ => prec.right(seq(
      choice(
        $.from,
        $._select_statement,
        $.set_operation,
      ),
      repeat1($.pipe_operator),
    )),

    // Only at the start of a statement, so that (table.x) is still a column.
    _table_pipe_query: $ => prec.right(seq(
      $.keyword_table,
      $.object_reference,
      repeat1($.pipe_operator),
    )),

    pipe_operator: $ => seq(
      '|>',
      choice(
        $.select,
        $.where,
        $.order_by,
        $.limit,
        $.join,
        $.cross_join,
        $.pivot,
        $.unpivot,
        $.tablesample,
        seq($.keyword_extend, $.select_expression),
        seq($.keyword_set, comma_list($.assignment, true)),
        seq($.keyword_drop, comma_list(alias($._qualified_field, $.field), true)),
        seq($.keyword_as, field('alias', $.identifier)),
        seq(
          $.keyword_aggregate,
          optional($.select_expression),
          optional(alias($._pipe_group_by, $.group_by)),
        ),
        seq(
          choice($.keyword_union, $.keyword_except, $.keyword_intersect, $.keyword_minus),
          optional(choice($.keyword_all, $.keyword_distinct)),
          $._select_statement,
        ),
      ),
    ),

    _pipe_group_by: $ => seq(
      $.keyword_group,
      $.keyword_by,
      comma_list($.term, true),
    ),

    values: $ => prec.right(seq(
      $.keyword_values,
      $.list,
      optional(
          repeat(
          seq(
            ',',
            $.list,
          ),
        ),
      ),
    )),

    index_hint: $ => seq(
      choice(
        $.keyword_force,
        $.keyword_use,
        $.keyword_ignore,
      ),
      $.keyword_index,
      optional(
        seq(
          $.keyword_for,
          $.keyword_join,
        ),
      ),
      wrapped_in_parenthesis(
        comma_list(field('index_name', $.identifier), true),
      ),
    ),

    join: $ => choice(
      $._qualified_join,
      // IntentumDiff patch: a natural join has no condition.
      seq(
        $.keyword_natural,
        optional(choice(
          seq(choice($.keyword_left, $.keyword_right, $.keyword_full), optional($.keyword_outer)),
          $.keyword_inner,
        )),
        $.keyword_join,
        $.relation,
      ),
    ),

    _qualified_join: $ => seq(
      optional(
        choice(
          $.keyword_left,
          seq($.keyword_full, $.keyword_outer),
          seq($.keyword_left, $.keyword_outer),
          $.keyword_right,
          seq($.keyword_right, $.keyword_outer),
          $.keyword_inner,
          $.keyword_full,
          // IntentumDiff patch: Spark and Databricks.
          seq(
            choice($.keyword_left, $.keyword_right),
            choice($.keyword_semi, $.keyword_anti),
          ),
        ),
      ),
      $.keyword_join,
      $.relation,
      optional($.index_hint),
      optional($.join),
      choice(
        seq(
          $.keyword_on,
          field("predicate", $._expression),
        ),
        seq(
          $.keyword_using,
          alias($._column_list, $.list),
        )
      )
    ),

    cross_join: $ => prec.right(
      seq(
        $.keyword_cross,
        $.keyword_join,
        $.relation,
        optional(
          seq(
            $.keyword_with,
            $.keyword_ordinality,
            optional(
              seq(
                $.keyword_as,
                field("alias", $.identifier),
                paren_list($.identifier),
              )
            )
          )
        )
      )
    ),

    lateral_join: $ => seq(
      optional(
        choice(
          // lateral joins cannot be right!
          $.keyword_left,
          seq($.keyword_left, $.keyword_outer),
          $.keyword_inner,
        ),
      ),
      $.keyword_join,
      $.keyword_lateral,
      choice(
        $.invocation,
        $.subquery,
      ),
      optional(
        choice(
          seq(
            $.keyword_as,
            field('alias', $.identifier),
          ),
          field('alias', $.identifier),
        ),
      ),
      $.keyword_on,
      choice(
        $._expression,
        $.keyword_true,
        $.keyword_false,
      ),
    ),

    lateral_cross_join: $ => seq(
      $.keyword_cross,
      $.keyword_join,
      $.keyword_lateral,
      choice(
        $.invocation,
        $.subquery,
      ),
      optional(
        choice(
          seq(
            $.keyword_as,
            field('alias', $.identifier),
          ),
          field('alias', $.identifier),
        ),
      ),
    ),

    where: $ => seq(
      $.keyword_where,
      field("predicate", $._expression),
    ),

    group_by: $ => prec.right(seq(
      $.keyword_group,
      $.keyword_by,
      choice(
        seq(
          comma_list(choice($._expression, $.grouping_sets), true),
          // IntentumDiff patch: MySQL, Hive and T-SQL.
          optional(seq($.keyword_with, choice($.keyword_rollup, $.keyword_cube))),
        ),
        // IntentumDiff patch: Databricks, Snowflake and DuckDB.
        $.keyword_all,
      ),
      optional($._having),
    )),

    grouping_sets: $ => seq(
      $.keyword_grouping,
      $.keyword_sets,
      paren_list($._expression, true),
    ),

    _having: $ => seq(
      $.keyword_having,
      $._expression,
    ),

    order_by: $ => prec.right(seq(
      $.keyword_order,
      $.keyword_by,
      comma_list($.order_target, true),
    )),

    order_target: $ => seq(
      $._expression,
      optional(
        choice(
          seq(
            choice(
              $.direction,
              seq(
                $.keyword_using,
                choice('<', '>', $._comparison),
              ),
            ),
            optional($._nulls_order),
          ),
          // IntentumDiff patch: NULLS FIRST and NULLS LAST do not need ASC or DESC.
          $._nulls_order,
        ),
      ),
    ),

    _nulls_order: $ => seq(
      $.keyword_nulls,
      choice($.keyword_first, $.keyword_last),
    ),

    _limit_clause: $ => prec.right(choice(
      seq($.limit, optional($.fetch)),
      seq($.offset, optional(choice($.limit, $.fetch))),
      $.fetch,
    )),

    _row_count: $ => choice(
      $.literal,
      $.parameter,
      $.parenthesized_expression,
      alias($._tsql_parameter, $.identifier),
    ),

    limit: $ => prec.right(seq(
      $.keyword_limit,
      choice($._row_count, $.keyword_all),
      optional($.offset),
    )),

    offset: $ => prec.right(seq(
      $.keyword_offset,
      $._row_count,
      optional(choice($.keyword_row, $.keyword_rows)),
    )),

    fetch: $ => seq(
      $.keyword_fetch,
      choice($.keyword_first, $.keyword_next),
      optional(seq($._row_count, optional($.keyword_percent))),
      choice($.keyword_row, $.keyword_rows),
      choice($.keyword_only, seq($.keyword_with, $.keyword_ties)),
    ),

    returning: $ => seq(
      $.keyword_returning,
      $.select_expression,
    ),

    _expression: $ => prec(1,
      choice(
        $.literal,
        alias(
          $._qualified_field,
          $.field,
        ),
        $.parameter,
        $.list,
        $.case,
        $.window_function,
        $.subquery,
        $.cast,
        alias($.implicit_cast, $.cast),
        $.exists,
        $.invocation,
        $.binary_expression,
        $.subscript,
        $.path_access,
        $.unary_expression,
        $.array,
        $.object_literal,
        $.field_access,
        $.interval,
        $.between_expression,
        $.parenthesized_expression,
        $.object_id,
      )
    ),

    parenthesized_expression: $ => prec(2,
      wrapped_in_parenthesis($._expression)
    ),

    subscript: $ => prec.left('binary_is',
      seq(
        field('expression', $._expression),
        "[",
        choice(
          field('subscript', $._expression),
          seq(
            field('lower', $._expression),
            ':',
            field('upper', $._expression),
          ),
        ),
        "]",
      ),
    ),

    // IntentumDiff patch: a field of a value, such as items[0].price or f(x).name
    field_access: $ => prec.left('binary_is', seq(
      field('expression', choice(
        $.subscript,
        $.invocation,
        $.field_access,
      )),
      '.',
      field('name', $.identifier),
    )),

    // IntentumDiff patch: a path into semi-structured data, such as raw:store.items[0].price
    path_access: $ => prec.right(seq(
      field('expression', choice(alias($._qualified_field, $.field), $.parameter, $.invocation)),
      ':',
      $._path_key,
      repeat(choice(seq(choice('.', ':'), $.identifier), $._path_index)),
    )),
    _path_key: $ => choice($.identifier, $._path_index),
    // Named, because unnamed tokens are not in the review tree: raw:a[*] is not raw:a.
    _path_index: $ => seq('[', choice($._expression, alias('*', $.path_wildcard)), ']'),

    op_other: $ => token(
      choice(
        '->',
        '->>',
        '#>',
        '#>>',
        '~',
        '!~',
        '~*',
        '!~*',
        '|',
        '&',
        '#',
        '<<',
        '>>',
        '<<=',
        '>>=',
        '##',
        '<->',
        '@>',
        '<@',
        '&<',
        '&>',
        '|>>',
        '<<|',
        '&<|',
        '|&>',
        '<^',
        '^>',
        '?#',
        '?-',
        '?|',
        '?-|',
        '?||',
        '@@',
        '@@@',
        '@?',
        '#-',
        '?&',
        '?',
        '-|-',
        '||',
        '^@',
        // IntentumDiff patch: overlap, null-safe equality, and LIKE as an operator.
        '&&',
        '<=>',
        '~~',
        '~~*',
        '!~~',
        '!~~*',
      ),
    ),

    binary_expression: $ => choice(
      ...[
        ['+', 'binary_plus'],
        ['-', 'binary_plus'],
        ['*', 'binary_times'],
        [$._division, 'binary_times'],
        ['^', 'binary_exp'],
        ['=', 'binary_relation'],
        ['<', 'binary_relation'],
        [$._comparison, 'binary_relation'],
        ['>', 'binary_relation'],
        [$.op_other, 'binary_other'],
        [$.keyword_is, 'binary_is'],
        [$.is_not, 'binary_is'],
        [$.keyword_like, 'pattern_matching'],
        [$.not_like, 'pattern_matching'],
        // IntentumDiff patch: `a LIKE b ESCAPE c`, and the arguments f(name => value) and
        // f(name := value). As operators they need no new place for an _expression.
        [$.keyword_escape, 'pattern_matching'],
        [$._argument_arrow, 'argument'],
        [$.similar_to, 'pattern_matching'],
        [$.at_time_zone, 'binary_is'],
        [$.not_similar_to, 'pattern_matching'],
        // binary_is precedence disambiguates `(is not distinct from)` from an
        // `is (not distinct from)` with a unary `not`
        [$.distinct_from, 'binary_is'],
        [$.not_distinct_from, 'binary_is'],
      ].map(([operator, precedence]) =>
        prec.left(precedence, seq(
          field('left', $._expression),
          field('operator', operator),
          field('right', $._expression)
        ))
      ),
      ...[
        [$.keyword_and, 'clause_connective'],
        [$.keyword_or, 'clause_disjunctive'],
      ].map(([operator, precedence]) =>
        prec.left(precedence, seq(
          field('left', $._expression),
          field('operator', operator),
          field('right', $._expression)
        ))
      ),
      ...[
        [$.keyword_in, 'binary_in'],
        [$.not_in, 'binary_in'],
      ].map(([operator, precedence]) =>
        prec.left(precedence, seq(
          field('left', $._expression),
          field('operator', operator),
          field('right', choice($.list, $.subquery))
        ))
      ),
    ),

    _comparison: _ => token(choice('<=', '>=', '!=', '<>')),
    _division: _ => token(choice('/', '%')),
    _argument_arrow: _ => token(choice('=>', ':=')),

    op_unary_other: $ => token(
      choice(
        '|/',
        '||/',
        '@',
        '~',
        '@-@',
        '@@',
        '#',
        '?-',
        '?|',
        '!!',
      ),
    ),

    unary_expression: $ => choice(
      ...[
        [$.keyword_not, 'unary_not'],
        [$.bang, 'unary_not'],
        [$.keyword_any, 'unary_not'],
        [$.keyword_some, 'unary_not'],
        [$.keyword_all, 'unary_not'],
        [$.op_unary_other, 'unary_other'],
        // IntentumDiff patch: -a. Named, because unnamed tokens are not in the review tree.
        [alias('-', $.op_unary_other), 'unary_not'],
        [alias('+', $.op_unary_other), 'unary_not'],
      ].map(([operator, precedence]) =>
        prec.left(precedence, seq(
          field('operator', operator),
          field('operand', $._expression)
        ))
      ),
    ),

    between_expression: $ => choice(
      ...[
            [$.keyword_between, 'between'],
            [seq($.keyword_not, $.keyword_between), 'between'],
        ].map(([operator, precedence]) =>
                prec.left(precedence, seq(
                field('left', $._expression),
                field('operator', operator),
                field('low', $._expression),
                $.keyword_and,
                field('high', $._expression)
            ))
        ),
    ),

    not_in: $ => seq(
      $.keyword_not,
      $.keyword_in,
    ),

    subquery: $ => wrapped_in_parenthesis(
      $._dml_read
    ),

    // IntentumDiff patch: DEFAULT, for VALUES (DEFAULT, 1).
    list: $ => paren_list(choice($._expression, $.keyword_default)),
    _expression_list: $ => comma_list($._expression, true),

    literal: $ => prec(2,
      choice(
        $._integer,
        $._decimal_number,
        $._literal_string,
        seq(/[bBxX]'([^']|'')*'/, repeat(/'([^']|'')*'/)),
        // The identifier should be followed by a string (no parenthesis allowed)
        seq($.identifier, $._single_quote_string),
        $.keyword_true,
        $.keyword_false,
        $.keyword_null,
      ),
    ),
    _double_quote_string: _ => /"[^"]*"/,
    // The norm specify that between two consecutive string must be a return,
    // but this is good enough.
    _single_quote_string: _ => seq(/([uU]&|[nN])?'([^']|'')*'/, repeat(/'([^']|'')*'/)),

    _postgres_escape_string: _ => /(e|E)'([^']|\\')*'/,

    _literal_string: $ => prec(
      1,
      choice(
        $._single_quote_string,
        $._double_quote_string,
        $._dollar_quoted_string,
        $._postgres_escape_string,
      ),
    ),
    _natural_number: _ => /\d+/,
    // A sign directly before digits is part of the number, not a unary operator.
    _integer: $ => signed_number(
      /(0[xX][0-9A-Fa-f]+(_[0-9A-Fa-f]+)*)|(0[oO][0-7]+(_[0-7]+)*)|(0[bB][01]+(_[01]+)*)|(\d+(_\d+)*([eE][+-]?\d+(_\d+)*)?)/
    ),
    _decimal_number: $ => signed_number(
      /((\d+(_\d+)*)?[.]\d+(_\d+)*([eE][+-]?\d+(_\d+)*)?)|(\d+(_\d+)*[.]([eE][+-]?\d+(_\d+)*)?)/
    ),
    bang: _ => '!',

    identifier: $ => choice(
      $._identifier,
      $._double_quote_string,
      $._tsql_parameter,
      // IntentumDiff patch: any text between backticks, such as `a-b` or delta.`/path`.
      $._backtick_quoted,
    ),
    _backtick_quoted: _ => /`([^`]|``)+`/,
    _tsql_parameter: $ => seq('@', $._identifier),
    // support nordic chars and umlaue
    _identifier: _ => /[A-Za-z_\u00C0-\u017F][0-9A-Za-z_\u00C0-\u017F]*/,
  }

});

function unsigned_type($, type) {
  return choice(
    seq($.keyword_unsigned, type),
    seq(
      type,
      optional($.keyword_unsigned),
      optional($.keyword_zerofill),
    ),
  )
}

function signed_number(digits) {
  return choice(
    digits,
    prec(3, seq(choice("-", "+"), digits)),
  );
}

function optional_parenthesis(node) {
  return prec.right(
    choice(
      node,
      wrapped_in_parenthesis(node),
    ),
  )
}

function wrapped_in_parenthesis(node) {
  if (node) {
    return seq("(", node, ")");
  }
  return seq("(", ")");
}

function parametric_type($, type, params = ['size']) {
  return prec.right(1,
    choice(
      type,
      seq(type, '(', $['_' + params.join('_')], ')'),
    ),
  )
}

function comma_list(field, requireFirst) {
  sequence = seq(field, repeat(seq(',', field)));

  if (requireFirst) {
    return sequence;
  }

  return optional(sequence);
}

function paren_list(field, requireFirst) {
  return wrapped_in_parenthesis(
    comma_list(field, requireFirst),
  )
}

function make_keyword(word) {
  str = "";
  for (var i = 0; i < word.length; i++) {
    str = str + "[" + word.charAt(i).toLowerCase() + word.charAt(i).toUpperCase() + "]";
  }
  return new RegExp(str);
}
