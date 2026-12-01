# Eigenius Languages for VS Code

A small, declarative TextMate extension for ESL and EigenQL. No language server,
activation code, build step, formatter, or runtime dependencies.

## Install locally

Copy this directory into VS Code's extensions directory:

```sh
mkdir -p "$HOME/.vscode/extensions"
cp -R eigenius/editors/vscode-esl "$HOME/.vscode/extensions/eigenius-esl-0.1.0"
```

Run **Developer: Reload Window**, then select **Eigenius ESL** from the language
indicator. Remove any earlier `"*.esl": "cpp"` association, or replace it with
`"*.esl": "esl"` in `files.associations`. For VS Code Insiders use its extensions
directory instead. This extension is local, not published to the Marketplace.

## Highlighting

| Syntax | TextMate scope |
| --- | --- |
| Namespace aliases and qualified-name prefixes | `entity.name.namespace.esl` |
| `class` / `data` declaration names and type references | `entity.name.type.esl` |
| `program` / `def` / `macro` / `merge_comorphism` names | `entity.name.function.esl` |
| `property` / `resource` / `axiom` / index names | `entity.name.constant.esl` |
| Declaration keywords | `keyword.declaration.esl` |
| Expression and binder keywords | `keyword.control.esl` |
| `Prop`, `Set`, `Type`, `Sort` | `storage.type.esl` |
| Contextual schema items | `keyword.other.schema.esl` |

Also handles line/non-nesting block comments, multiline double-quoted strings,
the lexer's five escapes, quoted identifiers, tight multi-segment qualified
names, booleans, numbers, rational/unit literal prefixes and operators.
Single quotes delimit identifiers, **not strings**. Namespace separators must
be tight: `br:Capability` is a qualified name; `x : T` is an annotation.

The authoritative sources are `kernel/src/esl/lexer.rs` (particularly
`lex_identifier`, `tight_qualified_tail`, and `lex_quoted_segment`) and
`kernel/src/esl/parser.rs`. The ESL guide's lexical structure and grammar
appendix provide additional context. The older CodeMirror mode is not the
keyword authority: it includes retired forms and omits newer forms.

### Limits

This is syntactic coloring, not validation or semantic highlighting. Type
references are recognized in annotation and schema type-list positions.
Dependent expressions can contain both terms and types, so names there are
necessarily approximate; arbitrary references elsewhere are not classified by
capitalization or by a symbol table. Contextual schema words are recognized by
their spelling and nearby punctuation rather than a complete ESL parser.
Constructor declarations do not receive dedicated declaration scopes.
Theme colors vary; some themes render several scope categories identically.

## Validate

Requires Node.js 20+ and VS Code's bundled `vscode-textmate` and
`vscode-oniguruma` modules. No package installation is needed:

```sh
cd eigenius/editors/vscode-esl
VSCODE_NODE_MODULES="/Applications/Visual Studio Code.app/Contents/Resources/app/node_modules" npm test
```

Adjust the application path for your installation. Tests exercise actual
Oniguruma/TextMate tokenization, declaration/type/prefix scopes, lexical edge
cases, and the shipped ontologies, parser fixtures and demo ESL corpus.
For a visual check, use **Developer: Inspect Editor Tokens and Scopes** in an
ESL file after installing.

## EigenQL

The same extension also contributes:

| Mode | Language ID | File associations | Scope |
| --- | --- | --- | --- |
| EigenQL | `eigenql` | `.eigenql`, `.eql` | `source.eigenql` |

These extensions are editor conveniences chosen here; they are not established
compiler input formats. The existing `.esl` association remains unchanged.
The extension's display name is now **Eigenius Languages**; its package ID and
installation directory are unchanged, so it replaces the earlier local copy.
Copy the updated directory using the installation command above and reload VS
Code. Select the mode manually for untitled buffers or other file extensions.

EigenQL is based on `kernel/src/query/lexer.rs` and `parser.rs`, including
`NAMESPACE`, `INTO`, `TOP`, `HOLDS`, `FAILS`, and `UNDECIDABLE`. It highlights
`?variables`, DEFINE names, pattern class names, property keys, namespace-qualified
calls, built-ins, booleans, numbers, Unicode string escapes, similarity (`~`),
and array iteration (`...`). Unlike ESL, query identifiers may contain hyphens;
query variables follow the lexer's narrower alphanumeric/underscore rule.
Keywords are case-sensitive. Namespace scopes are applied to qualified calls,
not arbitrary `name: value` pairs (which are property bindings in EigenQL).
Quoted full IRIs remain string-colored, including in class/property positions.

## EigenTT expressions use ESL

EigenTT surface expressions are part of ESL, not a separate editor language.
Use `.esl` files and the **Eigenius ESL** mode for `type_expr(...)`, `forall`,
`exists`, `pi`, `fun`, `Prop`, `Set`, `Type`, `Sort`, `universe`, and declarations.
There is no separate EigenTT mode or `.eigentt` file association. Serialized
`eigentt:Term` JSON chain representations should continue to use VS Code's JSON
mode.

Tests also check every current EigenQL keyword against the Rust lexer, tokenize
the guide's fenced EigenQL examples, and verify EigenTT surface expressions in ESL.