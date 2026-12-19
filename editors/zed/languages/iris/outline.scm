; Declarations, parameters, instances, sections and their arms, and choice
; branches. Zed nests the items by their ranges.
(parameter "param" @context name: (identifier) @name) @item
(type_declaration "type" @context name: (identifier) @name) @item
(let_declaration "let" @context name: (identifier) @name) @item
(read_declaration name: (identifier) @name) @item
(computed_declaration name: (identifier) @name) @item
(instances "instances" @name) @item
(sections "sections" @name) @item
(section_arm name: (identifier) @name) @item
(choice_branch tag: (identifier) @name) @item
