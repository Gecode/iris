; tree-sitter-iris/queries/highlights.scm with "otherwise" among the keywords.
; Later patterns take precedence in Zed, so the general (identifier) comes first.
(comment) @comment
(raw_reader) @keyword
(identifier) @variable
(path field: (identifier) @property)
[(integer) (big_integer)] @number
(float) @number.float
(boolean) @boolean
[(string) (pattern_string)] @string
(escape_sequence) @string.escape
(type_declaration name: (identifier) @type.definition)
(parameter name: (identifier) @variable.parameter)
(binder name: (identifier) @variable.parameter)
(array_reader index: (identifier) @variable.parameter)
(call_expression function: (identifier) @function.call)
(choice_branch tag: (identifier) @constructor)
(tag_expression tag: (identifier) @constructor)
[(primitive_reader) "int"] @type.builtin
["format" "comment" "stop" "ignore" "blank" "lines" "separators" "param" "instances" "key" "let" "type" "check" "at" "expect" "skip" "line" "of" "sections" "until" "eof" "other" "otherwise" "optional" "many" "required" "when" "default" "after" "if" "then" "else" "chars" "as" "indices" "from" "or" "keyed" "by" "matrix" "strict" "wrapped" "layout" "choice" "subtract" "decimal" "places" "one" "layouts" "full" "lower" "upper" "diagonal" "rows" "columns" "is" "in" "where"] @keyword
[":" "," "."] @punctuation.delimiter
["(" ")" "[" "]" "{" "}"] @punctuation.bracket
["=" "=>" ".." "..<" "|" "+" "-" "*" "/" "%" "!" "==" "!=" "<" ">" "<=" ">=" "&&" "||"] @operator
