; Blocks, sections, choices and layouts indent their contents between braces;
; brackets and parentheses that span lines do the same.
(_ "{" "}" @end) @indent
(_ "[" "]" @end) @indent
(_ "(" ")" @end) @indent
