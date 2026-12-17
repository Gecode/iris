(type_declaration name: (identifier) @name) @definition.type
(read_declaration name: (identifier) @name) @definition.field
(computed_declaration name: (identifier) @name) @definition.field
(let_declaration name: (identifier) @name) @definition.constant
(parameter name: (identifier) @name) @definition.constant
(section_arm name: (identifier) @name) @definition.field
(choice_branch tag: (identifier) @name) @definition.class
(call_expression function: (identifier) @name) @reference.call
