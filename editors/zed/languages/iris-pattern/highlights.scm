; tree-sitter-iris/pattern/queries/highlights.scm.
(text) @string
(literal_brace) @string.escape
(identifier) @variable
(capture name: (identifier) @variable.definition)
[(integer) (big_integer)] @number
(float_literal) @number.float
(boolean) @boolean
(string) @string
(primitive_reader) @type.builtin
["int" "subtract" "decimal" "places" "one" "of" "as" "indices" "from" "in" "where" "is" "layouts" "full" "lower" "upper" "diagonal" "by" "rows" "columns"] @keyword
["{" "}" "(" ")" "[" "]"] @punctuation.bracket
[":" "." ","] @punctuation.delimiter
[".." "..<" "+" "-" "*" "/" "%" "!" "==" "!=" "<=" ">=" "<" ">" "&&" "||" "|" "=>"] @operator
