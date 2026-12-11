## Resumo

Este PR dá ao modelo de terreno um workspace próprio, fora do [purplepen-Rust](https://github.com/pedrofsolival-ship-it/purplepen-Rust). A branch `main` já contém o histórico de `crates/pp-terrain` e `crates/pp-terrain-cli`, extraído com `git filter-repo`. Este PR acrescenta só a configuração necessária para compilar aqui.

## Alterações

- **`Cargo.toml` do workspace:** membros `pp-terrain` e `pp-terrain-cli`, dependências de terceiros nas versões do purplepen-Rust, os mesmos lints e os perfis de compilação.
- **`pp-dotnet`, `pp-graphics`, `pp-map`:** passam a vir do purplepen-Rust como dependências git fixadas no commit `c162838`.
- **Dependência de desenvolvimento `pp-skia`:** sai, porque só servia testes que já tinham sido retirados.
- **Restantes ficheiros:** `Cargo.lock` com as versões do purplepen-Rust; `README.md` com organização, compilação e testes excluídos; `LICENSE`, `rustfmt.toml` e `.gitignore`.

Purple Pen: pedrofsolival-ship-it/purplepen-Rust#12 (remoção do terreno no programa).

## Verificação

- `cargo build --workspace`: compila sem erros.
- `cargo test --workspace`: 48 testes passam, 0 falham, 1 fica ignorado (precisa dos dados de referência).
- `cargo clippy --workspace --all-targets`: sem avisos.

🤖 Generated with [Claude Code](https://claude.com/claude-code)

https://claude.ai/code/session_01HnVUz742kuLPZYnfhgnU75
