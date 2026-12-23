# 適合要件と規範定義元の索引
<!-- ond-spec-id: conformance/requirements-index -->

規範定義元とcase対応を各表に記し、入力条件と仕様由来期待値は[case索引](./cases/README.md)を参照する。

各適合caseは、ここに示す要件IDと対応する仕様を参照する。\
要件の詳細な定義は、各節に示す仕様を正とする。

## 字句・構文
<!-- ond-spec-id: conformance/requirements-lexical-syntax -->

詳細: [Syntax v1](../language/v1/lexical.md)、[Language v1](../language/v1/README.md)

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| SYN-01 | Unicode Letter/Nd識別子、ASCII限定公開判定、BOM/NUL | [SYN-01の定義元](../language/v1/lexical.md#source形式) | [unicode_identifiers_use_letter_and_decimal_digit_categoriesの入力・期待](./implementation-index.md#既存回帰と要件) |
| SYN-02 | UTF-8ファイル、LF/CRLF、空白、コメント | [SYN-02の定義元](../language/v1/lexical.md#source形式) | [eof_comments_bom_and_source_offsetsの入力・期待](./implementation-index.md#既存回帰と要件) |
| SYN-03 | 数値候補の最大長走査、2/8/10/16進整数とunderscore制約 | [SYN-03の定義元](../language/v1/lexical.md#source形式) | [integer_spellings_and_radicesの入力・期待](./implementation-index.md#既存回帰と要件)、[lexical-observations](./cases/lexical-observations.md) |
| SYN-04 | 数値候補の全体検査、decimal/hex float字句、文脈の型への直接丸め | [SYN-04の定義元](../language/v1/lexical.md#source形式) | [float_forms_and_exponent_boundariesの入力・期待](./implementation-index.md#既存回帰と要件)、[lexical-observations](./cases/lexical-observations.md) |
| SYN-05 | quoted/raw string、escape範囲、CR・LF | [SYN-05の定義元](../language/v1/lexical.md#source形式) | [strings_are_validated_even_without_hir_loweringの入力・期待](./implementation-index.md#既存回帰と要件) |
| SYN-06 | semicolon挿入・EOF・閉じ括弧前省略 | [SYN-06の定義元](../language/v1/lexical.md#semicolonと改行) | [eof_comments_bom_and_source_offsetsの入力・期待](./implementation-index.md#既存回帰と要件) |
| SYN-07 | 演算子優先順位7段階、同順位左結合、postfix as | [SYN-07の定義元](../language/v1/expressions.md#演算子の優先順位) | [static-precedence](./cases/static-precedence.md) |
| SYN-08 | grouped const/var/type、空文、末尾comma | [SYN-08の定義元](../language/v1/declarations.md#構文) | [delimiters_empty_statements_and_trailing_call_comma_are_supportedの入力・期待](./implementation-index.md#既存回帰と要件) |
| SYN-09 | call以外の式文、if/for clauseの文種制限 | [SYN-09の定義元](../language/v1/statements.md#静的成立条件) | [call_statements_are_allowed_in_control_flow_clausesの入力・期待](./implementation-index.md#既存回帰と要件) |
| SYN-10 | 明示された構文と静的条件に基づく受理とerror | [SYN-10の定義元](../language/v1/README.md#適用範囲) | [non_call_expression_statements_and_missing_separators_are_rejectedの入力・期待](./implementation-index.md#既存回帰と要件)、[source fileとscope](./cases/build-observations.md#source-file集合とpackage-scope) |
| SYN-11 | 関数型の名前省略・記載・混在、宣言は名前必須 | [SYN-11の定義元](../language/v1/declarations.md#関数) | [static-seed](./cases/static-seed.md) |
| SYN-12 | EBNFと本文の整合 | [SYN-12の定義元](../language/v1/lexical.md#文法の定義元) | [static-constant-contexts](./cases/static-constant-contexts.md)、[static-control-headers](./cases/static-control-headers.md)、[static-seed](./cases/static-seed.md) |

## package・名前解決・宣言
<!-- ond-spec-id: conformance/requirements-names-declarations -->

詳細: [Syntax v1](../language/v1/lexical.md)、[Language v1](../language/v1/README.md)、[パッケージbuild仕様](../build/packages.md)

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| PKG-01 | 全projectでmanifestの有効なnameが必須、実行rootの論理path、main.ondとfunc main、directoryとpackage名一致 | [PKG-01の定義元](../language/v1/names-and-scopes.md#packageとimport) | [static-scope](./cases/static-scope.md)、[static-seed](./cases/static-seed.md)、[interface-values](./cases/interface-values.md)、[source fileとscope](./cases/build-observations.md#source-file集合とpackage-scope) |
| PKG-02 | 相対import、root import禁止、存在しないimport、循環 | [PKG-02の定義元](../language/v1/names-and-scopes.md#packageとimport) | [static-scope](./cases/static-scope.md) |
| PKG-03 | import名のfile scope・同path重複・fileごとのalias | [PKG-03の定義元](../language/v1/names-and-scopes.md#scopeとshadowing) | [static-scope](./cases/static-scope.md)、[static-seed](./cases/static-seed.md) |
| PKG-04 | 公開/非公開のtype・const・global・function | [PKG-04の定義元](../language/v1/names-and-scopes.md#packageとimport) | [constants_resolve_across_packages_and_lexical_scopesの入力・期待](./implementation-index.md#既存回帰と要件)、[source fileとscope](./cases/build-observations.md#source-file集合とpackage-scope) |
| NAME-01 | package/local/parameterの重複宣言 | [NAME-01の定義元](../language/v1/names-and-scopes.md#scopeとshadowing) | [static-name-duplicates](./cases/static-name-duplicates.md)、[static-names](./cases/static-names.md) |
| NAME-02 | scope開始点、block/if/for scope、shadow | [NAME-02の定義元](../language/v1/names-and-scopes.md#scopeとshadowing) | [static-evaluation](./cases/static-evaluation.md)、[static-names](./cases/static-names.md) |
| NAME-03 | 組み込み型名・組み込み名のbinding禁止 | [NAME-03の定義元](../language/v1/names-and-scopes.md#scopeとshadowing) | [static-seed](./cases/static-seed.md) |
| NAME-04 | local bindingの読取り、非公開package宣言の到達性、import項目の参照 | [宣言の使用](../language/v1/names-and-scopes.md#宣言の使用) | [宣言の使用case](./cases/static-names.md#宣言の使用) |
| DECL-01 | 初期値からの型推論、型付きzero、初期値なし型必須 | [DECL-01の定義元](../language/v1/declarations.md#宣言) | [boundaries-declarations](./cases/boundaries-declarations.md) |
| DECL-02 | const適格性、aggregate/typed nil、cycle | [DECL-02の定義元](../language/v1/declarations.md#宣言) | [boundaries-declarations](./cases/boundaries-declarations.md) |
| DECL-03 | blank identifierの破棄、binding/storageなし | [DECL-03の定義元](../language/v1/names-and-scopes.md#scopeとshadowing) | [discards_preserve_calls_and_multi_value_positionsの入力・期待](./implementation-index.md#既存回帰と要件) |
| DECL-04 | :=の新規名必須・現blockの変数だけ再利用 | [DECL-04の定義元](../language/v1/names-and-scopes.md#scopeとshadowing) | [short_declarations_reuse_only_current_scope_variablesの入力・期待](./implementation-index.md#既存回帰と要件) |

## 型・変換・nil
<!-- ond-spec-id: conformance/requirements-types-conversions -->

詳細: [Language v1](../language/v1/README.md)

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| TYPE-01 | 構造型同一性、位置独立、非公開fieldのpackage区別 | [TYPE-01の定義元](../language/v1/types.md#型同一性) | [anonymous_structs_match_across_files_and_function_signaturesの入力・期待](./implementation-index.md#既存回帰と要件) |
| TYPE-02 | defined型の区別、同じunderlying typeを持つ型間の明示変換とpackage境界 | [TYPE-02の定義元](../language/v1/types.md#型同一性) | [同一package](./cases/regression-observations.md#defined_structs_stay_distinct_but_matching_underlying_casts_work)、[異なるpackage](./cases/regression-observations.md#異なるpackageの型の明示変換) |
| TYPE-03 | 配列長・参照先・関数parameter/result列の一致 | [TYPE-03の定義元](../language/v1/types.md#型同一性) | [nested_arrays_pointers_and_function_parameter_names_are_structuralの入力・期待](./implementation-index.md#既存回帰と要件) |
| TYPE-04 | 直接再帰拒否、pointer経由再帰受理 | [TYPE-04の定義元](../language/v1/types.md#型) | [recursive_pointer_elements_are_checked_after_resolutionの入力・期待](./implementation-index.md#既存回帰と要件) |
| CAST-01 | 型不一致の暗黙変換拒否 | [CAST-01の定義元](../language/v1/types.md#型同一性) | [boundaries-conversions](./cases/boundaries-conversions.md) |
| CAST-02 | 定数整数変換・実行時wrap変換 | [CAST-02の定義元](../language/v1/types.md#型同一性) | [numeric-casts](./cases/numeric-casts.md) |
| CAST-03 | 数値型間の明示変換、ties-even/trunc、NaN/Inf/範囲外 | [CAST-03の定義元](../language/v1/types.md#型同一性) | [numeric-casts](./cases/numeric-casts.md) |
| CAST-04 | `ond compile`での狭い整数とf32の実行時往復変換 | [CAST-04の定義元](../language/v1/types.md#狭い整数とf32の実行時往復変換)、[stack観測](../targets/kagura-v1/abi.md#7-stack-overflow) | [kagura-castsの実行時往復変換](./cases/kagura-casts.md#実行時往復変換) |
| NIL-01 | pointer/function/interface型nil、既定型なし、0とは別 | [NIL-01の定義元](../language/v1/types.md#nilとpointer) | [boundaries-conversions](./cases/boundaries-conversions.md)、[static-seed](./cases/static-seed.md) |
| COMP-01 | named structの埋め込みと最小深度でのmember選択 | [埋め込みと選択](../language/v1/types.md#structの埋め込み) | [composition](./cases/composition.md) |
| COMP-02 | method集合、interface合成・明示変換、nil・dispatch | [Interface](../language/v1/types.md#interface)、[ABI](../targets/kagura-v1/abi.md#interface-dispatch) | [composition](./cases/composition.md) |
| NIL-02 | 関数値のnil呼出しと引数評価 | [関数呼出し](../language/v1/runtime-behavior.md#関数呼出し) | [引数の副作用](./cases/string-lambda-defer.md#ラムダのcaptureと関数値)、[評価・fault](./cases/kagura-evaluation-combinations.md) |
| FUNC-01 | 関数リテラル、capture、unsafe境界、関数値のnil比較・asm binding | [関数リテラル](../language/v1/expressions.md#関数リテラル)、[関数型](../language/v1/types.md#関数型)、[asm binding](../language/v1/inline-assembly.md#bindingと型) | [ラムダのcaptureと関数値](./cases/string-lambda-defer.md#ラムダのcaptureと関数値)、[不成立入力](./cases/string-lambda-defer.md#不成立入力) |

## 数値・演算・評価順序
<!-- ond-spec-id: conformance/requirements-numeric-evaluation -->

詳細: [Syntax v1](../language/v1/lexical.md)、[Language v1](../language/v1/README.md)

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| NUM-01 | literal既定型/型文脈と整数8型の範囲 | [NUM-01の定義元](../language/v1/types.md#型) | [numeric-integers](./cases/numeric-integers.md) |
| NUM-02 | 定数算術の正確値、bitwiseのN-bit射影、値要求境界とruntime operandへのrange check | [NUM-02の定義元](../language/v1/static-checking.md#integer-constant-arithmetic) | [numeric-integers](./cases/numeric-integers.md)、[static-seed](./cases/static-seed.md) |
| NUM-03 | 定数shiftのu32 count、k mod N、左shift非wrap | [NUM-03の定義元](../language/v1/static-checking.md#integer-constant-arithmetic) | [numeric-integers](./cases/numeric-integers.md) |
| NUM-04 | 定数/動的div・rem、符号、0、min/-1 | [NUM-04の定義元](../language/v1/runtime-behavior.md#integer-arithmetic) | [numeric-integers](./cases/numeric-integers.md) |
| NUM-05 | runtime wrap・bitwise・signed/unsigned比較 | [NUM-05の定義元](../language/v1/runtime-behavior.md#integer-arithmetic) | [64 bit整数](./cases/numeric-wide.md#wideinteger)、 [numeric-integers](./cases/numeric-integers.md) |
| FP-01 | constant binary32/binary64各演算、signed zero/Inf/NaN | [FP-01の定義元](../language/v1/runtime-behavior.md#floating-point-arithmetic) | [numeric-float-vectors](./cases/numeric-float-vectors.md)、[numeric-floats](./cases/numeric-floats.md)、[static-seed](./cases/static-seed.md) |
| FP-02 | constant/runtimeの浮動小数点bits一致 | [FP-02の定義元](../language/v1/runtime-behavior.md#floating-point-arithmetic) | [binary64とf32の観測](./cases/numeric-wide.md#widefloat)、 [numeric-float-vectors](./cases/numeric-float-vectors.md) |
| FIX-01 | 固定小数点の量子化、演算・比較、除数zeroと範囲外 | [固定小数点算術](../language/v1/runtime-behavior.md#fixed-point-arithmetic) | [numeric-wide](./cases/numeric-wide.md) |
| FIX-02 | 固定小数点の格納bitsの再解釈、マスク、反転、シフト、複合代入 | [格納bitsの再解釈](../language/v1/types.md#格納bitsの再解釈)、[固定小数点のビット演算](../language/v1/runtime-behavior.md#固定小数点のビット演算) | [WIDE.fixed-bits](./cases/numeric-wide.md#widefixed-bits)、[WIDE.reject](./cases/numeric-wide.md#widereject) |
| OP-01 | operatorごとのoperand型・result型と型不一致error | [OP-01の定義元](../language/v1/expressions.md#式と評価順) | [boundaries-conversions](./cases/boundaries-conversions.md)、[boundaries-operators](./cases/boundaries-operators.md)、[operator-contracts](./cases/operator-contracts.md) |
| EVAL-01 | &&/\|\|短絡、callee→引数の左から右 | [EVAL-01の定義元](../language/v1/expressions.md#式と評価順) | [static-constant-contexts](./cases/static-constant-contexts.md) |
| EVAL-02 | 一般operand、代入LHSのindex/pointer→RHS→書込順 | [EVAL-02の定義元](../language/v1/statements.md#静的成立条件) | [static-evaluation](./cases/static-evaluation.md) 、[operator-contracts](./cases/operator-contracts.md) |

## 配列・struct・文字列・メモリ
<!-- ond-spec-id: conformance/requirements-aggregate-memory -->

詳細: [Language v1](../language/v1/README.md)、[Built-ins](../language/v1/builtins.md)、[Kagura machine](../targets/kagura-v1/machine.md)

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| AGG-01 | 固定長・定数長・推論長、key/穴/重複 | [AGG-01の定義元](../language/v1/types.md#配列とstruct) | [length_is_maximum_index_plus_one_not_last_indexの入力・期待](./implementation-index.md#既存回帰と要件) |
| AGG-02 | field名付きliteral、nested型明記 | [AGG-02の定義元](../language/v1/types.md#配列とstruct) | [memory_errors_have_source_locationsの入力・期待](./implementation-index.md#既存回帰と要件) |
| AGG-03 | aggregate値コピーとsource順・1回評価 | [AGG-03の定義元](../language/v1/types.md#配列とstruct) | [nested_aggregates_copy_by_value_and_pointers_alias_storageの入力・期待](./implementation-index.md#既存回帰と要件) |
| SLICE-01 | slice型、zero/populated literal、slice式、view、indexとslicing bounds、append・make・len・cap | [Slice型](../language/v1/types.md#slice)、[式文法](../language/v1/syntax.md#式)、[組み込み](../language/v1/builtins.md#5-slice組み込み)、[実行時動作](../language/v1/runtime-behavior.md#slice-viewとappend) | [slices](./cases/slices.md) |
| MAP-01 | 型付きリテラルの成立、評価順、キー重複、独立したmap生成 | [Mapリテラル](../language/v1/types.md#mapリテラル)、[パッケージレベルの初期値](../language/v1/execution.md#パッケージレベルの変数の初期値) | [map-literals](./cases/map-literals.md) |
| BUF-01 | ストレージの確保と解放、共有ハンドル、byteアクセス、raw pointer、初期化およびdefer | [Buffer操作](../language/v1/builtins.md#buffer操作)、[メモリ管理](../language/v1/execution.md#メモリ管理)、[Kaguraのfault](../targets/kagura-v1/machine.md#faultと観測結果) | [buffer](./cases/buffer.md) |
| BOUND-01 | arrayの定数境界拒否、動的bounds check | [BOUND-01の定義元](../language/v1/types.md#配列とstruct) | [arrays_including_string_literals_are_bounds_checked_but_raw_pointers_are_notの入力・期待](./implementation-index.md#既存回帰と要件) |
| PTR-01 | managed referenceの取得、参照外し、配列index、等値比較、nilと境界違反 | [型](../language/v1/types.md#nilとpointer)、[実行](../language/v1/runtime-behavior.md#managed-reference) | [Managed reference](./cases/managed-reference.md) |
| PTR-02 | distinct raw *T、unsafe限定、u32 index wrap、scalarの型幅・回数・順序 | [raw pointer型](../language/v1/types.md#nilとpointer)、[実行](../language/v1/runtime-behavior.md#raw-pointer-access)、[Kagura access](../targets/kagura-v1/machine.md#6-raw-pointer-access) | [raw-pointer](./cases/raw-pointer.md) |
| STR-01 | UTF-8・emoji・任意byte escapeとbyte len、raw string | [STR-01の定義元](../language/v1/expressions.md#文字列リテラル) | [static-seed](./cases/static-seed.md) |
| STR-02 | `string`値、byte操作、zero、連結、slice変換、範囲と不変性 | [文字列型](../language/v1/types.md#文字列型) | [文字列の演算と変換](./cases/string-lambda-defer.md#文字列の演算と変換)、[不成立入力](./cases/string-lambda-defer.md#不成立入力) |
| LEN-01 | builtin配列lenは定数u32を返しoperandを1回評価 | [LEN-01の定義元](../language/v1/builtins.md#41-配列に対する-len) | [array_len_preserves_one_operand_side_effect_and_runtime_faultsの入力・期待](./implementation-index.md#既存回帰と要件) |
| BI-02 | lenの型・arity、builtin名のbinding禁止、`str`は通常identifier | [BI-02の定義元](../language/v1/builtins.md#4-len) | [boundaries-builtins](./cases/boundaries-builtins.md) |
| BI-05 | hereの型・arity・論理位置 | [BI-05の定義元](../language/v1/builtins.md#6-here) | [boundaries-builtins](./cases/boundaries-builtins.md)、[hereの論理位置](./cases/boundaries-builtins.md#hereの論理位置) |
| MEM-03 | bounds check失敗のnon-return/fault契約 | [MEM-03の定義元](../language/v1/execution.md#メモリ管理) | [bounds_fault_precedes_destination_writeの入力・期待](./implementation-index.md#既存回帰と要件) |
| MEM-04 | raw pointerの有効領域と寿命を利用側が管理 | [MEM-04の定義元](../targets/kagura-v1/machine.md#6-raw-pointer-access) | [raw pointer](./cases/raw-pointer.md) |
| MEM-05 | 関数を越えて到達可能なmanaged storageの参照先と値を保持 | [メモリ管理](../language/v1/execution.md#メモリ管理) | [Managed storageの生存期間](./cases/memory-placement.md) |

## 制御フロー・関数・起動
<!-- ond-spec-id: conformance/requirements-flow-entry -->

詳細: [Syntax v1](../language/v1/lexical.md)、[Language v1](../language/v1/README.md)、[Kagura ABI](../targets/kagura-v1/abi.md)

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| FLOW-01 | if/else-if、for3形式、最内break/continue | [FLOW-01の定義元](../language/v1/statements.md#文と制御構文) | [executes_cfg_scopes_loops_and_short_circuitの入力・期待](./implementation-index.md#既存回帰と要件) |
| FLOW-02 | bool条件、必須block、loop外break/continue拒否 | [FLOW-02の定義元](../language/v1/statements.md#静的成立条件) | [static-control-headers](./cases/static-control-headers.md)、[static-evaluation](./cases/static-evaluation.md)、[static-flow](./cases/static-flow.md) |
| DEFER-01 | 遅延call、到達ごとの登録、評価時点と逆順実行、fault時の停止 | [defer](../language/v1/statements.md#defer) | [登録と正常終了](./cases/string-lambda-defer.md#deferの登録と正常終了)、[不成立入力](./cases/string-lambda-defer.md#不成立入力)、[外部移行](./cases/inline-assembly.md#asm-07noreturn-transfer-skips-defer) |
| FLOW-03 | 全経路return・終端loopの判定 | [FLOW-03の定義元](../language/v1/statements.md#静的成立条件) | [static-evaluation](./cases/static-evaluation.md)、[static-flow](./cases/static-flow.md) |
| FLOW-04 | switchの単一評価、定数label、default、明示fallthroughと節scope | [switch](../language/v1/statements.md#switch) | [switch](./cases/variadic-and-switch.md#switch) |
| FLOW-05 | コレクション反復の束縛と要素の読取り | [for ... in](../language/v1/statements.md#collection-iteration) | [コレクション反復](./cases/collection-iteration.md) |
| ASM-01 | asm文とbindingの識別・構文・名前境界 | [ASM-01の定義元](../language/v1/inline-assembly.md#構文) | [inline-assembly](./cases/inline-assembly.md) |
| ASM-02 | binding型、順序付きinput snapshot、register入出力変換 | [ASM-02の定義元](../language/v1/inline-assembly.md#bindingと型)、[評価](../language/v1/inline-assembly.md#評価と値の受渡し) | [inline-assembly](./cases/inline-assembly.md) |
| ASM-03 | Kagura命令構文、control-flow、register定義到達性、分岐範囲 | [ASM-03の定義元](../targets/kagura-v1/inline-assembly.md#命令構文)、[flow](../targets/kagura-v1/inline-assembly.md#register命令意味control-flow)、[定義到達性](../targets/kagura-v1/inline-assembly.md#定義到達性とregister制約) | [inline-assembly](./cases/inline-assembly.md) |
| ASM-04 | memory順序、fault、通常継続、noreturn移行とdefer | [ASM-04の定義元](../targets/kagura-v1/inline-assembly.md#effect順序停止)、[Ond制御](../language/v1/inline-assembly.md#通常継続と外部移行) | [inline-assembly](./cases/inline-assembly.md) |
| CALL-01 | 0/1/複数戻り値、展開位置・個数・型 | [CALL-01の定義元](../language/v1/declarations.md#関数) | [multiple_results_are_evaluated_once_and_forwardedの入力・期待](./implementation-index.md#既存回帰と要件) |
| CALL-02 | direct/indirect、forward/import/mutual recursion | [CALL-02の定義元](../language/v1/declarations.md#関数) | [calls_support_imports_forward_references_and_mutual_recursionの入力・期待](./implementation-index.md#既存回帰と要件) |
| CALL-03 | 可変長signatureの型同一性、末尾のslice受渡しと評価 | [可変長parameter](../language/v1/declarations.md#可変長parameter) | [可変長呼出し](./cases/variadic-and-switch.md#可変長呼出し)、[可変長Signature](./cases/interface-values.md#可変長signature) |
| CALL-04 | 名前付き戻り値のzero初期化、名前によらない型同一性、無名位置の先行評価とdefer後の読取り | [名前付き戻り値](../language/v1/declarations.md#名前付き戻り値)、[返却順序](../language/v1/statements.md#return) | [名前付き戻り値](./cases/string-lambda-defer.md#名前付き戻り値) |
| CALL-05 | method値の選択、receiver捕捉と呼出し | [method値](../language/v1/types.md#method値) | [receiverとsignature](./cases/composition.md#method値のreceiverとsignature)、[nil interface](./cases/composition.md#nil-interfaceのmethod値)、[静的成立条件](./cases/composition.md#method値の静的成立条件) |
| INIT-01 | file辞書順/import DFS/宣言順/各package1回 | [INIT-01の定義元](../language/v1/execution.md#初期化とエントリ) | [serialized_packages_link_identically_to_full_codegen_without_runtime_initializersの入力・期待](./implementation-index.md#既存回帰と要件) |
| INIT-02 | 全global事前zero、初期値の成立条件・評価・格納、格納先アドレスからの参照、確保失敗時の停止 | [INIT-02の定義元](../language/v1/execution.md#パッケージレベルの変数の初期値) | [静的検査と値](./cases/regression-observations.md#パッケージレベルの初期値と格納先参照)、[Kaguraの停止時観測](./cases/kagura-regression-observations.md#パッケージ初期化中の確保失敗) |
| INIT-03 | mainちょうど1つ/引数戻り値なし、initは通常の関数名として許可 | [INIT-03の定義元](../language/v1/execution.md#初期化とエントリ) | [static-scope](./cases/static-scope.md) |
| OUT-01 | caller指定のmain終了経路、ABI/rodata/layout/static link | [OUT-01の定義元](../language/v1/execution.md#build-output)、[Kagura ABI](../targets/kagura-v1/abi.md) | [Direct-2とlayout](./cases/numeric-wide.md#wideabi)、 [global_objects_use_checked_natural_bss_layout_and_abs32_relocationsの入力・期待](./implementation-index.md#既存回帰と要件) |
| OUT-02 | build toolのasset管理とsource入力の境界 | [OUT-02の定義元](../language/v1/execution.md#build-output) | [compile_project_does_not_predeclare_assetの入力・期待](./implementation-index.md#既存回帰と要件) |

## 診断と実装検証の追跡
<!-- ond-spec-id: conformance/requirements-diagnostics-ir -->

詳細: [Language v1](../language/v1/README.md)、[Kagura target契約](../targets/kagura-v1/README.md)、[実装追跡](./implementation-index.md)

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| DIAG-01 | source errorを位置付き診断で返し、全検査成功時に成功結果を得る | [DIAG-01の定義元](../language/v1/declarations.md#診断と成功結果) | [static-diagnostics](./cases/static-diagnostics.md)、[diagnostic-causes](./cases/diagnostic-causes.md) |
| DIAG-02 | Unicode/複数fileの診断位置 | [DIAG-02の定義元](../language/v1/declarations.md#診断と成功結果) | [static-diagnostics](./cases/static-diagnostics.md)、[static-seed](./cases/static-seed.md) |

## 成果物・build・target
<!-- ond-spec-id: conformance/requirements-artifact-build-target -->

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| ART-01 | JSON wire schemaとmanifest参照の整合 | [成果物](../artifacts.md) | [artifact-contracts](./cases/artifact-contracts.md)、[interface-values](./cases/interface-values.md) |
| DBG-01 | link前後debug schema、区間、unwindと不適合時の扱い | [debug](../debug-metadata/v1.md) | [debug-fault-contracts](./cases/debug-fault-contracts.md) |
| HASH-01 | canonical JSON、packageとバイナリ全bytesのSHA-256識別子 | [canonical/hash](../build/cache.md#canonical-json) | [artifact-contracts](./cases/artifact-contracts.md)、[package-hash](./cases/package-hash.md)、[interface-values](./cases/interface-values.md)、[binary識別子](./cases/executable-binaries.md#起動方式最終address識別子) |
| DEP-01 | Git edgeとlock v2の固定・照合 | [lock](../build/packages.md#git依存lock-v2) | [artifact-contracts](./cases/artifact-contracts.md) |
| LINK-01 | 配置、symbol集合、Call16/Jump16の形とpatch、ヘッダを反映した最終address | [linking](../linking.md) | [artifact-contracts](./cases/artifact-contracts.md)、[最終address](./cases/executable-binaries.md#起動方式最終address識別子) |
| BIN-01 | ONDXヘッダ・セクション表・padding・範囲のwire受理条件 | [標準実行バイナリ](../artifacts.md#標準実行バイナリ) | [wire](./cases/executable-binaries.md#wire入力と読出し) |
| BIN-02 | ROM直接参照・RAM全体コピー・zero初期化・容量・SP | [配置とロード](../artifacts.md#配置容量と出力範囲) | [ロード状態](./cases/executable-binaries.md#配置とロード状態) |
| BIN-03 | self/externalと前置起動処理を反映した最終address | [起動](../artifacts.md#外部起動とセルフ起動)、[最終配置](../linking.md#最終配置とstartup) | [起動・識別子](./cases/executable-binaries.md#起動方式最終address識別子) |
| CLI-01 | TOML設定元、入力省略、path、出力、引数error | [commands](../build/commands.md)、[設定](../build/packages.md#compileとlink設定) | [CLI](./cases/executable-binaries.md#cliのprojectとpath) |
| FAULT-01 | KaguraのCPU faultとOndの意味分類 | [fault対応](../targets/kagura-v1/machine.md#faultと観測結果) | [64 bit数値のfault](./cases/numeric-wide.md#widefault)、 [debug-fault-contracts](./cases/debug-fault-contracts.md) |

## Project role
<!-- ond-spec-id: conformance/requirements-roles -->

| ID | 要件の要約 | 規範定義元 | 対応するcase入力・期待 |
| --- | --- | --- | --- |
| ROLE-01 | 任意roles tableのnames、role未指定の構成、単一CLI追加roleとerror | [role設定](../build/roles.md#manifest設定)、[command](../build/commands.md#入出力と失敗時) | [設定とCLI](./cases/roles.md#設定とcli) |
| ROLE-02 | 共通sourceへの追加、role未指定でのblock除外、OR、入れ子積集合 | [集合と選択](../language/v1/roles.md#対象集合と選択)、[project選択](../build/roles.md#compile時の選択) | [選択](./cases/roles.md#role選択と生成)、[依存](./cases/roles.md#依存role) |
| ROLE-03 | source全体の字句・構文とrole名検査、選択後意味検査とimport採用 | [検査範囲](../language/v1/roles.md#検査範囲とimport) | [role block検査](./cases/roles.md#全role-block検査と非選択部分)、[import](./cases/roles.md#条件付きimport) |
| ROLE-04 | 通常/role文脈、対象集合包含、scope、同名宣言とproject境界 | [名前解決](../language/v1/roles.md#名前解決とscope)、[境界](../build/roles.md#project境界) | [可視性](./cases/roles.md#名前解決とscopeと補完)、[依存](./cases/roles.md#依存role) |
| ROLE-05 | カーソル位置の全role文脈による補完 | [LSP](../language/v1/roles.md#lspの補完と診断) | [補完](./cases/roles.md#名前解決とscopeと補完)、[source fileとscope](./cases/build-observations.md#source-file集合とpackage-scope) |
| ROLE-06 | 非選択コード・data・初期化の生成除外と原文位置 | [生成と位置](../build/roles.md#生成と位置) | [生成](./cases/roles.md#role選択と生成) |
| ROLE-07 | role付き公開hash入力、final設定・依存の解決roleと全cache・索引の失効 | [公開hash](../build/cache.md#公開識別子)、[cache入力](../build/roles.md#cache入力) | [hashと失効](./cases/roles.md#hashとcacheの失効)、[依存APIとcache](./cases/roles.md#依存apiとlspとcache) |
| ROLE-08 | finalのbool設定・既定値と全登録依存による参照の拒否 | [Final設定](../build/roles.md#final設定)、[登録graph](../build/roles.md#登録依存graphの成立条件) | [final設定と参照](./cases/roles.md#final設定と依存edgeの入力)、[final参照の拒否](./cases/roles.md#final参照の拒否) |
| ROLE-09 | 依存edgeの明示role・省略時選択とfinalに応じた成立条件 | [依存edge選択](../build/roles.md#依存edgeのrole選択) | [依存設定の入力](./cases/roles.md#final設定と依存edgeの入力)、[APIとcache](./cases/roles.md#依存apiとlspとcache) |
| ROLE-10 | 全登録依存経路の解決role一致と両経路を特定する診断 | [登録graph](../build/roles.md#登録依存graphの成立条件) | [経路整合](./cases/roles.md#依存経路の整合) |
