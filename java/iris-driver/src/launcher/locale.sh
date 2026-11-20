# The JVM names files in the encoding of LC_CTYPE, its sun.jnu.encoding, which
# no option can change. In an ASCII locale such as C or POSIX on Linux it can
# open no file whose path has a non-ASCII byte, so run the JVM in C.UTF-8 there
# when the system has it. Other locales keep their encoding; see java/README.md.
if [ "$( uname )" = Linux ] &&
   [ "$( locale charmap 2>/dev/null )" = ANSI_X3.4-1968 ] &&
   [ "$( LC_ALL=C.UTF-8 locale charmap 2>/dev/null )" = UTF-8 ]
then
    if [ -n "${LC_ALL-}" ]; then
        LC_ALL=C.UTF-8
        export LC_ALL
    else
        LC_CTYPE=C.UTF-8
        export LC_CTYPE
    fi
fi

