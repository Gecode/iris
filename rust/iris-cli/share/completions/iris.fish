# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_iris_global_optspecs
    string join \n h/help V/version
end

function __fish_iris_needs_command
    # Figure out if the current invocation already has a command.
    set -l cmd (commandline -opc)
    set -e cmd[1]
    argparse -s (__fish_iris_global_optspecs) -- $cmd 2>/dev/null
    or return
    if set -q argv[1]
        # Also print the command, so this can be used to figure out what it is.
        echo $argv[1]
        return 1
    end
    return 0
end

function __fish_iris_using_subcommand
    set -l cmd (__fish_iris_needs_command)
    test -z "$cmd"
    and return 1
    contains -- $cmd[1] $argv
end

complete -c iris -n "__fish_iris_needs_command" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_needs_command" -s V -l version -d 'Print version'
complete -c iris -n "__fish_iris_needs_command" -f -a "read" -d 'Read input and print a summary, plain record JSON or MiniZinc data'
complete -c iris -n "__fish_iris_needs_command" -f -a "list" -d 'List the instances of each input with their keys and rejections'
complete -c iris -n "__fish_iris_needs_command" -f -a "check" -d 'Check a reader spec without reading input'
complete -c iris -n "__fish_iris_needs_command" -f -a "fmt" -d 'Format reader specs in place, or preview changes'
complete -c iris -n "__fish_iris_needs_command" -f -a "gen" -d 'Generate code from a reader spec'
complete -c iris -n "__fish_iris_needs_command" -f -a "lsp" -d 'Serve the Iris language server over stdio'
complete -c iris -n "__fish_iris_needs_command" -f -a "conformance" -d 'Run conformance cases against an implementation driver'
complete -c iris -n "__fish_iris_needs_command" -f -a "completions" -d 'Print a shell completion script'
complete -c iris -n "__fish_iris_needs_command" -f -a "man-pages" -d 'Write man pages for iris and its commands to a directory'
complete -c iris -n "__fish_iris_needs_command" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c iris -n "__fish_iris_using_subcommand read" -l index -d 'Read the instance at the zero-based index N of each input' -r
complete -c iris -n "__fish_iris_using_subcommand read" -l key -d 'Read the instance whose key is K in each input. K is an int when the declared key is an int and K spells one, and a string otherwise' -r
complete -c iris -n "__fish_iris_using_subcommand read" -l param -d 'Supply an exact string value; each name may be given once' -r
complete -c iris -n "__fish_iris_using_subcommand read" -l stdin-filepath -d 'Name standard input PATH in diagnostics and output; requires the operand -' -r -F
complete -c iris -n "__fish_iris_using_subcommand read" -l library -d 'Register the library declared in FILE before the spec\'s names resolve; repeat to register several in order. - reads standard input' -r -F
complete -c iris -n "__fish_iris_using_subcommand read" -l max-file-bytes -d 'Refuse a reader spec, library or input longer than BYTES' -r
complete -c iris -n "__fish_iris_using_subcommand read" -l max-work -d 'Stop the operation on an input after UNITS units of work, which covers parameters, every instance, and the catalog or dzn output' -r
complete -c iris -n "__fish_iris_using_subcommand read" -l error-format -d 'Print an Iris error as text with its code, or as a canonical error document on one line. Either goes to standard error. With json, a stop at a limit and a file that cannot be read print a stop document' -r -f -a "human\t''
json\t''"
complete -c iris -n "__fish_iris_using_subcommand read" -l all -d 'Read every instance of each input'
complete -c iris -n "__fish_iris_using_subcommand read" -l summary -d 'Print names, types, scalar values, and array shapes (the default)'
complete -c iris -n "__fish_iris_using_subcommand read" -l json -d 'Print plain record JSON, one document per input; with --all, an array of records'
complete -c iris -n "__fish_iris_using_subcommand read" -l dzn -d 'Print MiniZinc data of the instance read'
complete -c iris -n "__fish_iris_using_subcommand read" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand list" -l param -d 'Supply an exact string value; each name may be given once' -r
complete -c iris -n "__fish_iris_using_subcommand list" -l stdin-filepath -d 'Name standard input PATH in diagnostics and output; requires the operand -' -r -F
complete -c iris -n "__fish_iris_using_subcommand list" -l library -d 'Register the library declared in FILE before the spec\'s names resolve; repeat to register several in order. - reads standard input' -r -F
complete -c iris -n "__fish_iris_using_subcommand list" -l max-file-bytes -d 'Refuse a reader spec, library or input longer than BYTES' -r
complete -c iris -n "__fish_iris_using_subcommand list" -l max-work -d 'Stop the operation on an input after UNITS units of work, which covers parameters, every instance, and the catalog or dzn output' -r
complete -c iris -n "__fish_iris_using_subcommand list" -l error-format -d 'Print an Iris error as text with its code, or as a canonical error document on one line. Either goes to standard error. With json, a stop at a limit and a file that cannot be read print a stop document' -r -f -a "human\t''
json\t''"
complete -c iris -n "__fish_iris_using_subcommand list" -l json -d 'Print the canonical catalog document of each input, one per line, instead of the listing'
complete -c iris -n "__fish_iris_using_subcommand list" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand check" -l stdin-filepath -d 'Name standard input PATH in diagnostics and output; requires the operand -' -r -F
complete -c iris -n "__fish_iris_using_subcommand check" -l library -d 'Register the library declared in FILE before the spec\'s names resolve; repeat to register several in order. - reads standard input' -r -F
complete -c iris -n "__fish_iris_using_subcommand check" -l max-file-bytes -d 'Refuse a reader spec, library or input longer than BYTES' -r
complete -c iris -n "__fish_iris_using_subcommand check" -l error-format -d 'Print an Iris error as text with its code, or as a canonical error document on one line. Either goes to standard error. With json, a stop at a limit and a file that cannot be read print a stop document' -r -f -a "human\t''
json\t''"
complete -c iris -n "__fish_iris_using_subcommand check" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand fmt" -l stdin-filepath -d 'Use this path for standard input\'s .editorconfig lookup' -r -F
complete -c iris -n "__fish_iris_using_subcommand fmt" -l check -d 'Leave files unchanged and exit 1 if formatting is needed'
complete -c iris -n "__fish_iris_using_subcommand fmt" -l diff -d 'Print a unified diff instead of writing files'
complete -c iris -n "__fish_iris_using_subcommand fmt" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand gen; and not __fish_seen_subcommand_from builder help" -l lang -d 'The language of the generated views' -r -f -a "rust\t''
python\t''
cpp\t''
java\t''
kotlin\t''
typescript\t''"
complete -c iris -n "__fish_iris_using_subcommand gen; and not __fish_seen_subcommand_from builder help" -l stdin-filepath -d 'Name standard input PATH in diagnostics and output; requires the operand -' -r -F
complete -c iris -n "__fish_iris_using_subcommand gen; and not __fish_seen_subcommand_from builder help" -l library -d 'Register the library declared in FILE before the spec\'s names resolve; repeat to register several in order. - reads standard input' -r -F
complete -c iris -n "__fish_iris_using_subcommand gen; and not __fish_seen_subcommand_from builder help" -l max-file-bytes -d 'Refuse a reader spec, library or input longer than BYTES' -r
complete -c iris -n "__fish_iris_using_subcommand gen; and not __fish_seen_subcommand_from builder help" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand gen; and not __fish_seen_subcommand_from builder help" -a "builder" -d 'Generate a builder program that prints the reader spec (Rust, Python, TypeScript, C++, Java or Kotlin)'
complete -c iris -n "__fish_iris_using_subcommand gen; and not __fish_seen_subcommand_from builder help" -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c iris -n "__fish_iris_using_subcommand gen; and __fish_seen_subcommand_from builder" -l lang -d 'The language of the program' -r -f -a "rust\t''
python\t''
cpp\t''
java\t''
kotlin\t''
typescript\t''"
complete -c iris -n "__fish_iris_using_subcommand gen; and __fish_seen_subcommand_from builder" -l stdin-filepath -d 'Name standard input PATH in diagnostics and output; requires the operand -' -r -F
complete -c iris -n "__fish_iris_using_subcommand gen; and __fish_seen_subcommand_from builder" -l library -d 'Register the library declared in FILE before the spec\'s names resolve; repeat to register several in order. - reads standard input' -r -F
complete -c iris -n "__fish_iris_using_subcommand gen; and __fish_seen_subcommand_from builder" -l max-file-bytes -d 'Refuse a reader spec, library or input longer than BYTES' -r
complete -c iris -n "__fish_iris_using_subcommand gen; and __fish_seen_subcommand_from builder" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand gen; and __fish_seen_subcommand_from help" -f -a "builder" -d 'Generate a builder program that prints the reader spec (Rust, Python, TypeScript, C++, Java or Kotlin)'
complete -c iris -n "__fish_iris_using_subcommand gen; and __fish_seen_subcommand_from help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c iris -n "__fish_iris_using_subcommand lsp" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand conformance" -l driver-id -d 'Select this driver\'s known-failure annotations; omitted means no exemptions' -r
complete -c iris -n "__fish_iris_using_subcommand conformance" -l filter -d 'Select cases whose paths contain this text' -r
complete -c iris -n "__fish_iris_using_subcommand conformance" -l skip -d 'Report cases whose paths contain this text as skipped instead of running them; repeatable' -r
complete -c iris -n "__fish_iris_using_subcommand conformance" -l version -d 'Language version used by the cases and driver' -r
complete -c iris -n "__fish_iris_using_subcommand conformance" -l timeout -d 'Positive timeout in seconds per case' -r
complete -c iris -n "__fish_iris_using_subcommand conformance" -l counts-json -d 'Write the counts by operation and area to this file as JSON' -r -F
complete -c iris -n "__fish_iris_using_subcommand conformance" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand completions" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand man-pages" -s h -l help -d 'Print help'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "read" -d 'Read input and print a summary, plain record JSON or MiniZinc data'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "list" -d 'List the instances of each input with their keys and rejections'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "check" -d 'Check a reader spec without reading input'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "fmt" -d 'Format reader specs in place, or preview changes'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "gen" -d 'Generate code from a reader spec'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "lsp" -d 'Serve the Iris language server over stdio'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "conformance" -d 'Run conformance cases against an implementation driver'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "completions" -d 'Print a shell completion script'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "man-pages" -d 'Write man pages for iris and its commands to a directory'
complete -c iris -n "__fish_iris_using_subcommand help; and not __fish_seen_subcommand_from read list check fmt gen lsp conformance completions man-pages help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c iris -n "__fish_iris_using_subcommand help; and __fish_seen_subcommand_from gen" -f -a "builder" -d 'Generate a builder program that prints the reader spec (Rust, Python, TypeScript, C++, Java or Kotlin)'
