import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { test } from 'node:test';
import oniguruma from 'vscode-oniguruma';
import textmate from 'vscode-textmate';

test('1.0 strings and captures recover on the next physical line', async t => {
  const require = createRequire(import.meta.url);
  await oniguruma.loadWASM(await readFile(require.resolve('vscode-oniguruma/release/onig.wasm')));
  const registry = new textmate.Registry({
    onigLib: Promise.resolve(oniguruma),
    loadGrammar: async () => textmate.parseRawGrammar(
      await readFile(new URL('../iris-1.0.tmLanguage.json', import.meta.url), 'utf8'),
      'iris-1.0.tmLanguage.json',
    ),
  });
  t.after(() => registry.dispose());
  const grammar = await registry.loadGrammar('source.iris.1.0');
  for (const broken of [
    'text = "unclosed',
    'text = "bad \\q escape"',
    'line "{x:int',
    'line "{x:one of \\"unclosed',
    'line "{x:int"',
  ]) {
    const first = grammar.tokenizeLine(broken, textmate.INITIAL);
    const line = 'line "{after:int}"';
    const next = grammar.tokenizeLine(line, first.ruleStack);
    const name = next.tokens.find(token => token.startIndex === line.indexOf('after'));
    assert.ok(name.scopes.includes('meta.capture.iris'), broken);
    assert.ok(name.scopes.includes('variable.other.definition.iris'), broken);
    const standalone = grammar.tokenizeLine(line, textmate.INITIAL);
    assert.deepEqual(next.tokens, standalone.tokens, broken);
    assert.equal(next.ruleStack.equals(standalone.ruleStack), true, broken);
  }
});
