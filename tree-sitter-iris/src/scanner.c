// Reads line breaks and counts the open brackets, inside which a break is a
// blank.
#include "tree_sitter/parser.h"
#include <stdlib.h>

enum {
  OPEN_PAREN,
  CLOSE_PAREN,
  OPEN_BRACKET,
  CLOSE_BRACKET,
  BRACKET_BREAK,
  NEWLINE,
  IN_STRING // Never read: it is valid where a string continues.
};

typedef struct {
  uint16_t depth;
} Scanner;

void *tree_sitter_iris_external_scanner_create(void) {
  return calloc(1, sizeof(Scanner));
}
void tree_sitter_iris_external_scanner_destroy(void *payload) { free(payload); }
unsigned tree_sitter_iris_external_scanner_serialize(void *payload,
                                                     char *buffer) {
  const Scanner *scanner = payload;
  if (scanner->depth == 0)
    return 0;
  buffer[0] = (char)(scanner->depth & 0xff);
  buffer[1] = (char)(scanner->depth >> 8);
  return 2;
}
void tree_sitter_iris_external_scanner_deserialize(void *payload,
                                                   const char *buffer,
                                                   unsigned length) {
  Scanner *scanner = payload;
  scanner->depth =
      length == 2
          ? (uint16_t)((unsigned char)buffer[0] | (unsigned char)buffer[1] << 8)
          : 0;
}

static bool emit(TSLexer *lexer, unsigned symbol) {
  lexer->advance(lexer, false);
  lexer->result_symbol = (TSSymbol)symbol;
  return true;
}

static bool blank(int32_t c) { return c == ' ' || c == '\t'; }

// Reads one LF or CRLF.
static bool line_end(TSLexer *lexer) {
  if (lexer->lookahead == '\r')
    lexer->advance(lexer, false);
  if (lexer->lookahead != '\n')
    return false;
  lexer->advance(lexer, false);
  return true;
}

// Reads consecutive breaks, with the blanks and comments between them.
static bool newline(TSLexer *lexer) {
  if (!line_end(lexer))
    return false;
  do {
    while (blank(lexer->lookahead))
      lexer->advance(lexer, false);
    if (lexer->lookahead == '#')
      while (!lexer->eof(lexer) && lexer->lookahead != 0 &&
             (lexer->lookahead < '\n' || lexer->lookahead > '\r'))
        lexer->advance(lexer, false);
    lexer->mark_end(lexer);
  } while (line_end(lexer));
  lexer->result_symbol = NEWLINE;
  return true;
}

bool tree_sitter_iris_external_scanner_scan(void *payload, TSLexer *lexer,
                                            const bool *valid) {
  Scanner *scanner = payload;
  // Error recovery marks every symbol valid; no state of the grammar does.
  bool recovering = valid[IN_STRING] && valid[OPEN_PAREN];
  if (valid[IN_STRING] && !recovering)
    return false;
  while (blank(lexer->lookahead))
    lexer->advance(lexer, true);
  switch (lexer->lookahead) {
  case '(':
  case '[': {
    unsigned symbol = lexer->lookahead == '(' ? OPEN_PAREN : OPEN_BRACKET;
    if (!valid[symbol])
      return false;
    if (scanner->depth < UINT16_MAX)
      scanner->depth++;
    return emit(lexer, symbol);
  }
  case ')':
  case ']': {
    unsigned symbol = lexer->lookahead == ')' ? CLOSE_PAREN : CLOSE_BRACKET;
    if (!valid[symbol])
      return false;
    if (scanner->depth > 0)
      scanner->depth--;
    return emit(lexer, symbol);
  }
  case '\r':
  case '\n':
    // A state that expects a break and no bracket is not inside a bracket, or
    // follows `is`: an error left the count too high, or both tokens fit.
    if (valid[NEWLINE] && !valid[OPEN_PAREN] && !valid[CLOSE_PAREN] &&
        !valid[OPEN_BRACKET] && !valid[CLOSE_BRACKET])
      return newline(lexer);
    if (scanner->depth > 0 && !recovering) {
      if (!line_end(lexer))
        return false;
      lexer->result_symbol = BRACKET_BREAK;
      return true;
    }
    if (!valid[NEWLINE])
      return false;
    // A bracket that an error left open ends with its line.
    scanner->depth = 0;
    return newline(lexer);
  default:
    return false;
  }
}
