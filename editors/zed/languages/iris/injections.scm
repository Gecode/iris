; Pattern strings are injected as the hidden Iris Pattern language
; (languages/iris-pattern), as tree-sitter-iris/queries/injections.scm does.
((pattern_string (string_content) @injection.content)
 (#set! injection.language "Iris Pattern")
 (#set! injection.include-children))
