// Copyright 2026 The Eigenius Authors. Licensed under Apache-2.0.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { test, before } = require('node:test');
const { createRequire } = require('node:module');

// Use VS Code's own tokenizer without adding runtime or build dependencies.
// Set VSCODE_NODE_MODULES to the application's Resources/app/node_modules.
const modules = process.env.VSCODE_NODE_MODULES;
if (!modules) throw new Error('Set VSCODE_NODE_MODULES to VS Code’s app/node_modules directory; see README.md.');
const vscodeRequire = createRequire(path.resolve(modules, 'package.json'));
const textmate = vscodeRequire('vscode-textmate');
const oniguruma = vscodeRequire('vscode-oniguruma');
const root = path.resolve(__dirname, '..');
let grammar;
let queryGrammar;

before(async () => {
  const wasm = fs.readFileSync(vscodeRequire.resolve('vscode-oniguruma/release/onig.wasm'));
  await oniguruma.loadWASM(wasm.buffer.slice(wasm.byteOffset, wasm.byteOffset + wasm.byteLength));
  const registry = new textmate.Registry({
    onigLib: Promise.resolve({
      createOnigScanner: patterns => new oniguruma.OnigScanner(patterns),
      createOnigString: value => new oniguruma.OnigString(value),
    }),
    loadGrammar: async scope => {
      const contribution = require('../package.json').contributes.grammars.find(item => item.scopeName === scope);
      return contribution ? JSON.parse(fs.readFileSync(path.join(root, contribution.path), 'utf8')) : null;
    },
  });
  grammar = await registry.loadGrammar('source.esl');
  queryGrammar = await registry.loadGrammar('source.eigenql');
});

function tokenize(source, language = grammar) {
  let state = textmate.INITIAL;
  return source.split('\n').map(line => {
    const result = language.tokenizeLine(line, state);
    state = result.ruleStack;
    return result.tokens.map(token => ({
      text: line.slice(token.startIndex, token.endIndex),
      scopes: token.scopes,
    }));
  });
}

function hasScope(source, text, scope, language = grammar) {
  const tokens = tokenize(source, language).flat();
  assert.ok(tokens.some(token => token.text === text && token.scopes.includes(scope)),
    `${JSON.stringify(text)} should have ${scope}: ${JSON.stringify(tokens)}`);
}

test('extension manifest registers ESL and valid language configuration', () => {
  const manifest = require('../package.json');
  assert.deepEqual(manifest.contributes.languages.map(language => language.id), ['esl', 'eigenql']);
  assert.deepEqual(manifest.contributes.grammars.map(item => item.scopeName), ['source.esl', 'source.eigenql']);
  assert.equal(manifest.contributes.grammars[0].scopeName, 'source.esl');
  assert.deepEqual(manifest.contributes.languages[0].extensions, ['.esl']);
  const config = require('../esl-language-configuration.json');
  new RegExp(config.wordPattern);
  for (const language of manifest.contributes.languages) {
    const configuration = JSON.parse(fs.readFileSync(path.join(root, language.configuration), 'utf8'));
    new RegExp(configuration.wordPattern);
    assert.ok(manifest.contributes.grammars.some(item => item.language === language.id));
  }
});

test('ESL highlights EigenTT surface expressions without a separate mode', () => {
  hasScope('type_expr(forall (P : Prop) => P -> P)', 'forall', 'keyword.control.esl');
  hasScope('universe u; Sort u', 'Sort', 'storage.type.esl');
  hasScope('data ex:Claim : Prop {}', 'Claim', 'entity.name.type.esl');
});

test('EigenQL distinguishes variables, patterns, properties and namespace calls', () => {
  hasScope('MATCH Dog(?d) { short_name: ?name }', 'Dog', 'entity.name.type.eigenql', queryGrammar);
  hasScope('MATCH Dog(?d) { short_name: ?name }', '?d', 'variable.other.query.eigenql', queryGrammar);
  hasScope('MATCH Dog(?d) { short_name: ?name }', 'short_name', 'variable.other.property.eigenql', queryGrammar);
  hasScope('WHERE cap:within_tolerance(?d) HOLDS', 'cap', 'entity.name.namespace.eigenql', queryGrammar);
  hasScope('WHERE cap:within_tolerance(?d) HOLDS', 'within_tolerance', 'entity.name.function.eigenql', queryGrammar);
  hasScope('DEFINE /* rule */\nAncestor(?x, ?z) FROM', 'Ancestor', 'entity.name.function.eigenql', queryGrammar);
});

test('EigenQL keywords are case-sensitive and respect hyphenated identifiers', () => {
  const lexer = fs.readFileSync(path.resolve(root, '../../kernel/src/query/lexer.rs'), 'utf8');
  const table = lexer.slice(lexer.indexOf('let kind = match word.as_str()'));
  const keywords = [...table.matchAll(/"([A-Z]+)" => TokenKind::/g)].map(match => match[1]);
  assert.ok(keywords.length > 30);
  for (const word of keywords) {
    const tokens = tokenize(word, queryGrammar).flat();
    assert.ok(tokens.some(token => token.scopes.some(scope => /^(keyword\.|support.function)/.test(scope))), word);
  }
  const tokens = tokenize('match MATCH-extra COUNT-items true-value TRUE', queryGrammar).flat();
  assert.ok(tokens.every(token => !token.scopes.some(scope => /^(keyword\.|support.function|constant.language)/.test(scope))));
});

test('EigenQL strings, unicode escapes, retrieval and array iteration', () => {
  hasScope('"MATCH ?x"', 'MATCH ?x', 'string.quoted.double.eigenql', queryGrammar);
  hasScope('"\\u03BB"', '\\u03BB', 'constant.character.escape.eigenql', queryGrammar);
  hasScope('"\\q"', '\\q', 'invalid.illegal.escape.eigenql', queryGrammar);
  hasScope('/* MATCH\n?x */', '?x ', 'comment.block.eigenql', queryGrammar);
  hasScope('WHERE ?text ~ "kinase" TOP 5', '~', 'keyword.operator.eigenql', queryGrammar);
  hasScope('MATCH ?x { items: [?item, ...] }', '...', 'punctuation.definition.rest.eigenql', queryGrammar);
  hasScope('RETURN [] { count: COUNT(?x), value: -1.5e-3 }', '1.5e-3', 'constant.numeric.eigenql', queryGrammar);
});

test('tokenize EigenQL fenced examples in the complete user guide', () => {
  const directory = path.resolve(root, '../../docs/guides/eigenql');
  let examples = 0;
  for (const file of fs.readdirSync(directory).filter(name => name.endsWith('.md'))) {
    const source = fs.readFileSync(path.join(directory, file), 'utf8');
    for (const match of source.matchAll(/^```eigenql[^\n]*\n([\s\S]*?)^```/gm)) {
      const lines = tokenize(match[1] + '\n', queryGrammar);
      const scopes = lines.at(-1).flatMap(token => token.scopes);
      assert.ok(!scopes.some(scope => scope.startsWith('comment.') || scope.startsWith('string.')), file);
      examples++;
    }
  }
  assert.ok(examples > 20, `Only found ${examples} EigenQL examples`);
  console.log(`Tokenized ${examples} EigenQL guide examples.`);
});

test('namespace prefixes, declaration names and type references are distinct', () => {
  hasScope('namespace br = "urn:example";', 'br', 'entity.name.namespace.esl');
  hasScope('class br:Capability {}', 'Capability', 'entity.name.type.esl');
  hasScope('property br:needed : core:string {}', 'needed', 'entity.name.constant.esl');
  hasScope('property br:needed : core:string {}', 'string', 'entity.name.type.esl');
  hasScope('data br:Claim : br:Capability -> Prop {}', 'Capability', 'entity.name.type.esl');
  hasScope('data br:Claim : br:Capability -> Prop {}', 'Prop', 'storage.type.esl');
  hasScope('def br:f : Set = Set;', 'f', 'entity.name.function.esl');
});

test('declarations tolerate intervening comments and newlines', () => {
  hasScope('class /* vocabulary */\nbr:Capability {}', 'Capability', 'entity.name.type.esl');
  hasScope('namespace // prefix\nbr = "urn:example";', 'br', 'entity.name.namespace.esl');
  hasScope('axiom ex:a : Prop\naxiom ex:b : Prop', 'b', 'entity.name.constant.esl');
  hasScope('axiom ex:a : Prop\nclass ex:C {}', 'class', 'keyword.declaration.esl');
});

test('quoted identifiers and multi-segment names are not strings or keywords', () => {
  hasScope("resource 'program':'obo-foundry' : core:Class {}", "'program'", 'entity.name.namespace.esl');
  hasScope("resource ex:'14e82c39' : core:Class {}", "'14e82c39'", 'entity.name.constant.esl');
  hasScope('def ex:v : ex:Colour = ex:Colour:mk;', 'Colour:mk', 'source.esl');
  const tokens = tokenize('core:resource core:Type programmatic').flat();
  assert.ok(tokens.every(token => !token.scopes.includes('keyword.declaration.esl')));
  assert.ok(tokens.every(token => !token.scopes.includes('storage.type.esl')));
});

test('schema items, binders, builtin forms and sorts', () => {
  hasScope('class ex:C { requires ex:p; }', 'requires', 'keyword.other.schema.esl');
  hasScope('property ex:p : core:resource { class_types enc:EncodedClaim, enc:DiscourseUnit; }', 'DiscourseUnit', 'entity.name.type.esl');
  hasScope('axiom ex:a : forall (x : core:string) => Prop;', 'forall', 'keyword.control.esl');
  hasScope('type_expr(forall (P : Prop) => P)', 'type_expr', 'support.function.builtin.esl');
  hasScope('universe u; Sort u', 'Sort', 'storage.type.esl');
  hasScope('alias p = Prop in p', 'alias', 'keyword.control.esl');
});

test('strings, comments, escapes, rationals, units and operators', () => {
  hasScope('"class br:C // text"', 'class br:C // text', 'string.quoted.double.esl');
  hasScope('/* class\n br:C */', ' br:C ', 'comment.block.esl');
  hasScope('"a\\n"', '\\n', 'constant.character.escape.esl');
  hasScope('"a\\q"', '\\q', 'invalid.illegal.escape.esl');
  hasScope('r"37/180"', 'r', 'storage.type.literal.esl');
  hasScope('u"s^-1·m^2"', 'u', 'storage.type.literal.esl');
  hasScope('0.05r 1e-3', '0.05r', 'constant.numeric.esl');
  hasScope('formula(x-2)', '-', 'keyword.operator.esl');
  hasScope('true false', 'true', 'constant.language.boolean.esl');
});

test('tokenize shipped ESL corpus without regex errors or unterminated contexts', () => {
  const repo = path.resolve(root, '../..');
  let files = 0;
  for (const relative of ['ontologies', 'kernel/tests/fixtures', 'demo']) {
    const directory = path.join(repo, relative);
    for (const entry of fs.readdirSync(directory, { recursive: true })) {
      if (!entry.endsWith('.esl')) continue;
      const file = path.join(directory, entry);
      const source = fs.readFileSync(file, 'utf8');
      const lines = tokenize(source + '\n');
      const scopes = lines.at(-1).flatMap(token => token.scopes);
      assert.ok(!scopes.some(scope => scope.startsWith('comment.') || scope.startsWith('string.')),
        `Unterminated comment/string at EOF: ${file}`);
      files++;
    }
  }
  assert.ok(files > 20, `Expected representative corpus, found ${files} files`);
  console.log(`Tokenized ${files} repository ESL files.`);
});