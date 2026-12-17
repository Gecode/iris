// Decodes source-string escapes without changing the source or its offsets.
#include "tree_sitter/parser.h"
#include <string.h>

enum { TEXT, IDENTIFIER, INTEGER, BIG_INTEGER, FLOAT, STRING, SPACE };
static const char *tokens[] = {
    "text",    "identifier", "integer", "big_integer", "float_literal",
    "string",  "space",      "int",     "subtract",    "float",
    "bigint",  "decimal",    "places",  "word",        "rest",
    "one",     "of",         "as",      "indices",     "from",
    "in",      "where",      "true",    "false",       "is",
    "layouts", "full",       "lower",   "upper",       "diagonal",
    "by",      "rows",       "columns", "{",           "}",
    "{{",      "}}",         ":",       "..",          "..<",
    "(",       ")",          "[",       "]",           ".",
    ",",       "+",          "-",       "*",           "/",
    "%",       "!",          "==",      "!=",          "<=",
    ">=",      "<",          ">",       "&&",          "||",
    "|",       "=>"};

// Read one decoded scalar. Tree-sitter retains all consumed source bytes.
static int32_t scalar(TSLexer *lexer) {
  int32_t c = lexer->lookahead;
  if (lexer->eof(lexer))
    return -1;
  lexer->advance(lexer, false);
  if (c != '\\')
    return c;
  c = lexer->lookahead;
  lexer->advance(lexer, false);
  switch (c) {
  case 'n':
    return '\n';
  case 'r':
    return '\r';
  case 't':
    return '\t';
  case '"':
  case '\\':
    return c;
  case 'u': {
    if (lexer->lookahead != '{')
      return -1;
    lexer->advance(lexer, false);
    int32_t value = 0;
    unsigned digits = 0;
    while (((lexer->lookahead >= '0' && lexer->lookahead <= '9') ||
            (lexer->lookahead >= 'a' && lexer->lookahead <= 'f') ||
            (lexer->lookahead >= 'A' && lexer->lookahead <= 'F')) &&
           digits < 6) {
      c = lexer->lookahead;
      value = value * 16 + (c <= '9' ? c - '0' : (c | 32) - 'a' + 10);
      lexer->advance(lexer, false);
      digits++;
    }
    if (!digits || lexer->lookahead != '}' || value > 0x10ffff ||
        (value >= 0xd800 && value <= 0xdfff))
      return -1;
    lexer->advance(lexer, false);
    return value;
  }
  default:
    return -1;
  }
}
static bool name_start(int32_t c) {
  return c == '_' || (c >= 'a' && c <= 'z') || (c >= 'A' && c <= 'Z');
}
static bool digit(int32_t c) { return c >= '0' && c <= '9'; }
static bool emit(TSLexer *lexer, unsigned symbol) {
  lexer->result_symbol = symbol;
  return true;
}
void *tree_sitter_iris_pattern_external_scanner_create(void) { return NULL; }
void tree_sitter_iris_pattern_external_scanner_destroy(void *payload) {
  (void)payload;
}
unsigned tree_sitter_iris_pattern_external_scanner_serialize(void *payload,
                                                             char *buffer) {
  (void)payload;
  (void)buffer;
  return 0;
}
void tree_sitter_iris_pattern_external_scanner_deserialize(void *payload,
                                                           const char *buffer,
                                                           unsigned length) {
  (void)payload;
  (void)buffer;
  (void)length;
}

bool tree_sitter_iris_pattern_external_scanner_scan(void *payload,
                                                    TSLexer *lexer,
                                                    const bool *valid) {
  (void)payload;
  // Decline Tree-sitter's all-symbols error-recovery probe.
  if (valid[TEXT] && valid[IDENTIFIER])
    return false;
  int32_t c = scalar(lexer);
  if (c < 0)
    return false;
  lexer->mark_end(lexer);
  if (valid[TEXT]) {
    if (c == '{' || c == '}') {
      char brace[3] = {(char)c, 0, 0};
      int32_t next = scalar(lexer);
      if (next == c) {
        brace[1] = (char)c;
        lexer->mark_end(lexer);
      }
      for (unsigned i = SPACE + 1; i < sizeof(tokens) / sizeof(tokens[0]); i++)
        if (valid[i] && strcmp(tokens[i], brace) == 0)
          return emit(lexer, i);
      return false;
    }
    while ((c = scalar(lexer)) >= 0 && c != '{' && c != '}')
      lexer->mark_end(lexer);
    return emit(lexer, TEXT);
  }
  if (c == ' ' || c == '\t' || c == '\n' || c == '\r') {
    if (!valid[SPACE])
      return false;
    while ((c = scalar(lexer)) == ' ' || c == '\t' || c == '\n' || c == '\r')
      lexer->mark_end(lexer);
    return emit(lexer, SPACE);
  }
  if (name_start(c)) {
    char name[32] = {0};
    unsigned length = 0;
    do {
      if (length + 1 < sizeof(name))
        name[length] = (char)c;
      length++;
      lexer->mark_end(lexer);
      c = scalar(lexer);
    } while (name_start(c) || digit(c));
    if (length < sizeof(name))
      for (unsigned i = SPACE + 1; i < sizeof(tokens) / sizeof(tokens[0]); i++)
        if (valid[i] && strcmp(tokens[i], name) == 0)
          return emit(lexer, i);
    return valid[IDENTIFIER] && emit(lexer, IDENTIFIER);
  }
  if (digit(c)) {
    do {
      lexer->mark_end(lexer);
      c = scalar(lexer);
    } while (digit(c));
    unsigned kind = INTEGER;
    if (c == 'n' && valid[BIG_INTEGER]) {
      lexer->mark_end(lexer);
      return emit(lexer, BIG_INTEGER);
    }
    if (c == '.') {
      c = scalar(lexer);
      if (!digit(c))
        return valid[INTEGER] && emit(lexer, INTEGER);
      do {
        lexer->mark_end(lexer);
        c = scalar(lexer);
      } while (digit(c));
      kind = FLOAT;
    }
    if (c == 'e' || c == 'E') {
      c = scalar(lexer);
      if (c == '+' || c == '-')
        c = scalar(lexer);
      if (!digit(c))
        return valid[kind] && emit(lexer, kind);
      do {
        lexer->mark_end(lexer);
        c = scalar(lexer);
      } while (digit(c));
      kind = FLOAT;
    }
    return valid[kind] && emit(lexer, kind);
  }
  if (c == '"' && valid[STRING]) {
    while ((c = scalar(lexer)) >= 0 && c != '"') {
      if (c == '\\')
        scalar(lexer);
    }
    if (c != '"')
      return false;
    lexer->mark_end(lexer);
    return emit(lexer, STRING);
  }
  char operator[4] = {0};
  int best = -1;
  for (unsigned length = 0; length < 3 && c > 0 && c < 128; length++) {
    operator[length] = (char)c;
    bool prefix = false;
    for (unsigned i = SPACE + 1; i < sizeof(tokens) / sizeof(tokens[0]); i++) {
      if (!valid[i] || strncmp(tokens[i], operator, length + 1) != 0)
        continue;
      prefix = true;
      if (strlen(tokens[i]) == length + 1) {
        best = (int)i;
        lexer->mark_end(lexer);
      }
    }
    if (!prefix)
      break;
    c = scalar(lexer);
  }
  return best >= 0 && emit(lexer, (unsigned)best);
}
