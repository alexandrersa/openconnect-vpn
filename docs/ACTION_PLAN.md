# Plano de Ação — OpenConnect VPN GUI

Plano para (1) eliminar os problemas conhecidos, (2) elevar a interface a um nível
"incrível, amigável, seguro e rápido" e (3) entregar builds instaláveis para
**Windows, Linux e macOS**.

Este documento foi produzido aplicando as regras de
[ciembor/agent-rules-books](https://github.com/ciembor/agent-rules-books)
(*A Philosophy of Software Design*, *Clean Code*, *Refactoring.Guru*,
*Release It!*, *The Pragmatic Programmer*, *Working Effectively with Legacy Code*,
*DDD*) e as skills de engenharia de Matt Pocock (`to-spec`, `to-tickets`, `tdd`,
`code-review`, `diagnosing-bugs`, `codebase-design`, `wizard`).

---

## 1. Objetivo e escopo

| Objetivo | Resultado mensurável |
| --- | --- |
| Resolver problemas conhecidos | Zero itens P0/P1 abertos na tabela de §3 |
| Interface incrível e amigável | Fluxo de conexão em ≤ 3 ações; erros acionáveis; tema claro/escuro; acessível por teclado |
| Seguro | Nenhuma entrada do usuário vira opção de linha de comando; execução privilegiada restrita a um wrapper fixo |
| Rápido | Idle sem repaint contínuo; startup < 300 ms; binário ≤ 15 MB por plataforma |
| Todos os sistemas | Instaladores assinados: `.msi`/`.exe` (Windows), `.AppImage`/`.deb`/`.rpm` (Linux), `.app` universal notarizado (macOS) |

Fora de escopo nesta fase: auto-update, suporte a múltiplos túneis simultâneos,
versão mobile.

---

## 2. Como este plano usa as skills

| Fase | Regras/skills aplicadas | Por quê |
| --- | --- | --- |
| M0 Fundação | `writing-for-agents`, `GLOSSARY.md`, `to-spec` | Alinhar vocabulário e contrato antes de mexer no código |
| M0 Segurança | *Release It!* (fail visibly, validate untrusted input), `diagnosing-bugs` | Entrada hostil e falha explícita |
| M1 Multiplataforma | `codebase-design` (módulos profundos, seams reais), *A Philosophy of Software Design* (pull complexity downward), *Working Effectively with Legacy Code* (seams de caracterização) | Um único `VpnBackend` profundo; detalhe de SO escondido atrás de portas internas |
| M2 UI/UX | *Clean Code* (nomes, funções pequenas), `prototype` (variantes descartáveis), `domain-modeling` | Redesenho com protótipo antes do commit |
| M3 Distribuição | *Release It!* (deploy como parte do sistema), `wizard` (segredos de assinatura) | Empacotamento, assinatura e rollback |
| M4 Qualidade | `tdd` (red-green vertical), `code-review` (Standards + Spec), *Refactoring.Guru* (cheiro → tratamento) | Regressão protegida e refactor controlado |

### Vocabulário compartilhado (ubiquitous language)

- **Perfil**: provedor + protocolo OpenConnect (ex.: `GlobalProtect` → `gp`).
- **Túnel**: processo `openconnect` ativo e interface de rede configurada.
- **Porta** (*port*): contrato pequeno que esconde um detalhe de SO.
- **Adaptador**: implementação de uma porta para um SO.
- **Sonda** (*probe*): verificação de que o túnel realmente subiu, sem depender de texto de stdout.
- **Sessão**: par `(pid, tempo de início)` que identifica o túnel de forma inequívoca.
- **Estado**: arquivo local que registra a sessão para permitir desconexão segura.

---

## 3. Known issues (diagnóstico com evidência)

Nenhuma issue aberta no GitHub; os itens abaixo vêm das limitações documentadas,
do README e da leitura do código.

| ID | Severidade | Problema | Evidência | Fase |
| --- | --- | --- | --- | --- |
| KI-1 | **P0** | **Injeção de argumentos**: servidor iniciado por `-` vira opção do `openconnect` executado como root (ex.: `--script=/tmp/x`) | `ServerAddress::parse` só rejeita espaço (`src/domain/credentials.rs:68`); args montados em `openconnect_args` (`src/infrastructure/openconnect.rs:273`) | M0 |
| KI-2 | **P0** | Execução privilegiada só existe no Linux; Windows/macOS compilam mas não conectam | `ensure_supported_platform` (`src/infrastructure/openconnect.rs:53`) | M1 |
| KI-3 | **P1** | Caminhos absolutos fixos (`/usr/sbin/openconnect`, `/usr/bin/pkexec`, `/bin/kill`) quebram em NixOS, macOS (Homebrew) e Windows | `OpenConnectConfig::default` (`.../openconnect.rs:33`) | M1 |
| KI-4 | **P1** | Identificação por PID usa apenas `comm`; risco de **matar processo errado** por reuso de PID | `is_openconnect_process` (`.../openconnect.rs:313`), `disconnect` (`.../openconnect.rs:193`) | M0 |
| KI-5 | **P1** | PID em `temp_dir` previsível → escrita segue symlink; sem diretório por usuário com 0700 | `user_pid_file` (`.../openconnect.rs:288`), `store_vpn_pid` (`:300`) | M0 |
| KI-6 | P1 | Detecção de conexão por *parse* de texto em inglês (`connected as`, `cstp connected`) e janela fixa de 8 s | `output_says_connected` (`.../openconnect.rs:371`), `OPENCONNECT_OBSERVATION_WINDOW` (`:22`) | M1 |
| KI-7 | P1 | Não há cancelamento de conexão em andamento; fechar a janela pode deixar processo órfão | worker sem token (`src/ui/app.rs:155`), loop bloqueante (`.../openconnect.rs:101`) | M1 |
| KI-8 | P1 | `--non-inter` impede MFA/OTP; sem certificado, SSO/SAML, `--authgroup` ou pin de servidor | `openconnect_args` (`.../openconnect.rs:273`) | M1 |
| KI-9 | P2 | i18n duplicada: enum de domínio com strings em português e `Catalog` com 9 idiomas | `ConnectionState::label` (`src/domain/connection.rs:17`), `CredentialError::Display` (`src/domain/credentials.rs:145`) | M2 |
| KI-10 | P2 | Janela fixa 520×700, não redimensionável, sem ícone de app, sem tema escuro/sistema | `main.rs:10`, ausência de `with_icon` | M2 |
| KI-11 | P2 | Enter dispara ação primária globalmente (inclusive ao editar o servidor); sem ordem de foco clara | `update` (`src/ui/app.rs:305`) | M2 |
| KI-12 | P2 | Sem alternância de visibilidade da senha, sem validação inline, sem "copiar diagnóstico" | `render_card` (`src/ui/app.rs:373`) | M2 |
| KI-13 | P2 | Repaint de 1 s mesmo ocioso; fonte CJK e assets embutidos carregados sempre; assets mortos no bundle | `update` (`src/ui/app.rs:316`), `configure_fonts` (`src/ui/theme.rs:25`), `assets/vpn-background.jpg`, `Inter-Regular.ttf`, `JetBrainsMono-Regular.ttf` sem uso | M4 |
| KI-14 | **P1** | Distribuição não instalável: macOS entrega binário solto (sem `.app`, não assinado); Windows `.exe` sem instalador/ícone/assinatura; Linux sem `.AppImage`/`.deb`/`.rpm`/polkit policy | `.github/workflows/release.yml:106`, `:87`, `:35` | M3 |

---

## 4. Arquitetura-alvo (módulos profundos)

O `VpnBackend` atual mistura quatro responsabilidades: lançar processo,
elevar privilégio, supervisionar sessão e persistir estado. O alvo mantém **uma
interface pequena para a UI** e esconde o SO atrás de **portas internas** (seams
reais, pois já sabemos que variam por SO).

```mermaid
graph TD
    UI[ui::VpnApp] -->|usa| BE[VpnBackend]
    BE --> OC[OpenConnectBackend]
    OC --> LOC[Locator]
    OC --> ELEV[Elevator]
    OC --> PROC[ProcessGuard]
    OC --> STORE[StateStore]
    OC --> PROBE[ConnectionProbe]
    OC --> ARGS[args builder puro]
    LOC -.-> L[linux.rs]
    LOC -.-> M[macos.rs]
    LOC -.-> W[windows.rs]
    ELEV -.-> L
    ELEV -.-> M
    ELEV -.-> W
    PROC -.-> L
    PROC -.-> M
    PROC -.-> W
```

Contratos (esboço; nomes são o contrato):

```rust
pub trait Elevator: Send + Sync {
    /// Executa um comando fixo e elevado. Nunca monta shell a partir de entrada do usuário.
    fn run_elevated(&self, spec: &CommandSpec) -> VpnResult<Child>;
    fn terminate(&self, session: &SessionId) -> VpnResult<()>;
}

pub trait ProcessGuard: Send + Sync {
    /// (pid, start_time) — imune a reuso de PID.
    fn identify(&self, root_pid: u32) -> Option<SessionId>;
    fn is_alive(&self, session: &SessionId) -> bool;
}

pub trait StateStore: Send + Sync {
    fn load(&self) -> Option<SessionId>;
    fn save(&self, session: &SessionId) -> VpnResult<()>;
    fn clear(&self);
}

pub trait Locator: Send + Sync {
    fn openconnect(&self) -> Option<PathBuf>;
    fn vpnc_script(&self) -> Option<PathBuf>;
}
```

Regras de design aplicadas:

- **Profundidade**: a UI continua vendo só `preflight / connect / disconnect / is_connected`.
- **Pull complexity downward**: cada SO resolve seus caminhos, elevação e checagem de processo.
- **Uma fonte de verdade para cópia**: o domínio devolve enums; só `i18n` produz texto.
- **Args puros e testáveis**: `openconnect_args` permanece função pura, agora com validação forte antes.
- **Sem adaptador especulativo**: `windows.rs`/`macos.rs` só entram porque o requisito é explícito.

Mapa de arquivos proposto (incremental, sem reescrever tudo):

```text
src/infrastructure/
  openconnect/
    mod.rs        # OpenConnectBackend composto por portas
    args.rs       # construção e validação de argumentos (puro)
    probe.rs      # sonda de túnel (script hook / interface)
  platform/
    mod.rs        # factory cfg(target_os)
    linux.rs
    macos.rs
    windows.rs
src/cli.rs        # --doctor, --version (diagnóstico headless)
```

---

## 5. Matriz de plataformas

| SO | Arch | Elevação | Verificação de processo | Estado | Empacotamento | Assinatura |
| --- | --- | --- | --- | --- | --- | --- |
| Linux | x86_64, aarch64 | `pkexec` + polkit policy restrita a wrapper | `/proc` + start time | `$XDG_RUNTIME_DIR` 0700 | `.AppImage`, `.deb`, `.rpm`, tar.gz | opcional (GPG) |
| Windows | x86_64, arm64 | `ShellExecuteEx` `runas` (UAC) sobre helper | Win32 `OpenProcess` + creation time | `%LOCALAPPDATA%` | NSIS `.exe` + `.msi` | Authenticode (EV ideal) |
| macOS | universal (arm64+x86_64) | helper privilegiado via `SMAppService`; fallback `osascript` endurecido | `libproc` + start time | `~/Library/Application Support` | `.app` + `.dmg` | Developer ID + notarização |

Dependências de runtime por SO (documentar e checar no `--doctor`):

- **Linux**: `openconnect`, `polkit`, `vpnc-script` (ou `--script` próprio), agente polkit gráfico.
- **macOS**: `openconnect` (Homebrew) **ou** binário embutido, `vpnc-script`, autorização de admin, `utun`.
- **Windows**: `openconnect.exe` embutido, driver TAP/Wintun assinado, script de configuração equivalente. **Maior risco técnico → spike obrigatório (T-1.0).**

---

## 6. Fases e tickets

Formato inspirado em `to-tickets`: cada ticket é um *tracer bullet* com
critério de conclusão verificável e arestas de bloqueio.

> **Status de execução:** ✅ T-0.3, T-0.4 e T-0.5 concluídos (validação de
> servidor, sessão imune a reuso de PID e diretório de estado 0700).
> ✅ T-0.1 concluído (`GLOSSARY.md` + `AGENTS.md` na raiz).
> ✅ T-0.2 concluído (`docs/CONNECTION_FLOW.md`: fluxo, modos de auth, modos de
> falha, cancelamento e sonda).
> 🔶 T-0.7 parcial: CI com cache (`Swatinem/rust-cache`) e `cargo audit`;
> MSRV declarada em `Cargo.toml` (`rust-version = "1.85"`).
> ✅ T-1.8 concluído (`--doctor`, `--version`, `--help`).
> 🔶 T-1.1/T-1.2/T-1.3 parciais: porta `Platform` com adaptadores Linux e
> macOS; `windows.rs` ainda é stub (`supports_automatic_connections = false`).
> 🔶 T-1.6 parcial: `request_cancel` + `AtomicBool` no backend, com gatilho
> na UI (Esc durante a conexão, fechar a janela e botão "Cancelar"); falta
> `join`/timeout explícito para garantir processos sem órfãos.
> 🔶 T-1.7 parcial: auth group, pin de servidor e certificado de cliente
> implementados (`ConnectionOptions`, campos no formulário,
> `--authgroup=`/`--servercert=`/`--certificate=`/`--sslkey=`, testes). Faltam
> SSO/SAML e TOTP.
> 🔶 T-2.2/T-2.3 parciais: janela redimensionável, ícone, tema claro/escuro/
> sistema, campos alinhados à esquerda, validação inline e mostrar/ocultar a
> senha; falta persistir tamanho/posição e o aviso de Caps Lock.
> ✅ T-4.1 concluído: repaint só sob evento quando ocioso; spinner a 100 ms
> apenas durante conexão/desconexão; polling de 1 s só com túnel ativo.
> 🔶 T-4.2 parcial: fonte CJK carregada sob demanda; assets mortos seguem no
> bundle.
> `cargo test --all-targets`, `cargo clippy -- -D warnings` e `cargo fmt` verdes.
> Pendentes: T-0.6, T-1.0, T-1.4, T-1.5, e o
> restante de M2–M4.

### M0 — Fundação, contrato e segurança (estimativa: 1 semana)

| ID | Entrega | Onde | Conclusão |
| --- | --- | --- | --- |
| T-0.1 | `GLOSSARY.md` + `AGENTS.md` mínimos (vocabulário e comandos de validação) | raiz | Agente novo navega sem perguntar |
| T-0.2 | Spec do fluxo de conexão e dos modos de autenticação (`to-spec`) | `docs/` | Spec aprovada antes de código |
| T-0.3 | **Validar servidor**: hostname/IP/URL opcional; rejeitar `-`, espaços, caracteres de controle; teste de injeção | `src/domain/credentials.rs` | Teste `given_server_starting_with_dash_when_parsing_then_rejected` verde |
| T-0.4 | **Sessão imune a PID reuse**: persistir `(pid, start_time)`; validar antes de `kill` | `StateStore`, `ProcessGuard` | Teste de PID reciclado não mata processo |
| T-0.5 | Diretório de estado por usuário, 0700, escrita sem seguir symlink | `StateStore` | Permissões verificadas em teste |
| T-0.6 | Polkit policy + wrapper de argumentos fixos | `packaging/linux/` | `pkexec` só autoriza o wrapper |
| T-0.7 | CI: cache, `rust-toolchain.toml` (MSRV), `cargo audit` | `.github/workflows/ci.yml` | Pipeline < 10 min com cache |

Blocos: T-0.3 → T-0.4 → T-0.5/T-0.6; T-0.2 libera M1.

### M1 — Multiplataforma real (estimativa: 2–3 semanas)

| ID | Entrega | Conclusão |
| --- | --- | --- |
| T-1.0 | **Spike Windows**: provar `openconnect` + driver + script elevado num VM | Conexão real documentada ou decisão de fallback |
| T-1.1 | Extrair portas `Locator/Elevator/ProcessGuard/StateStore/Probe` | `VpnBackend` público inalterado; testes com fakes |
| T-1.2 | `linux.rs` (pkexec, `/proc`, XDG) atrás das portas | Suíte Linux verde |
| T-1.3 | `macos.rs` (helper/`osascript` endurecido, `libproc`, Application Support) | Conexão e desconexão reais no macOS |
| T-1.4 | `windows.rs` (runas, Win32, LocalAppData) | Conexão e desconexão reais no Windows |
| T-1.5 | **Sonda de túnel** por hook de script/interface, não por stdout | Conexão detectada sem depender de idioma do openconnect |
| T-1.6 | Cancelamento com token + timeout + `join`; sem órfãos ao fechar | Teste: cancelar durante conexão encerra o processo |
| T-1.7 | Modos de autenticação: senha, certificado, SSO/SAML (`--external-browser`), `--authgroup`, pin `--servercert` | Cada modo coberto por teste de args |
| T-1.8 | `--doctor` (checa binário, script, driver, privilégio, DNS) | `openconnect-vpn-gui --doctor` retorna relatório legível |

Blocos: T-1.0 antes de T-1.4; T-1.1 antes de T-1.2..T-1.4.

### M2 — Interface incrível e amigável (estimativa: 2 semanas)

| ID | Entrega | Conclusão |
| --- | --- | --- |
| T-2.1 | Protótipo de 3 variantes de layout (`prototype`) e escolha | Variante escolhida com justificativa |
| T-2.2 | Janela redimensionável, tamanho/posição persistidos, ícone, tema claro/escuro/sistema | Reabre no mesmo tamanho; ícone na taskbar/Dock |
| T-2.3 | Campos: alinhamento à esquerda, validação inline, mostrar/ocultar senha, aviso de Caps Lock | Erros aparecem sob o campo |
| T-2.4 | Fluxo de teclado: Tab ordenado, Enter no último campo envia, Esc cancela, foco visível | Teste de UI cobre foco e Enter |
| T-2.5 | Estado com spinner, "Cancelar", tempo de sessão e "Reconectar" | Conectar/desconectar sem travar a UI |
| T-2.6 | Painel de erro expansível com "Copiar diagnóstico" (redigido) | Nenhum segredo no texto copiado |
| T-2.7 | Perfis não secretos (servidor, perfil, usuário, modo de auth) no diretório de config do SO | Perfil recarrega sem senha |
| T-2.8 | Unificar i18n: remover strings do domínio; catálogo completo por idioma | Teste de completude cobre todos os campos |
| T-2.9 | Acessibilidade: contraste AA, rótulos, tamanho de fonte, escala de DPI | Checklist AA verificado |

Blocos: T-2.1 antes de T-2.2..T-2.6; T-2.8 independente.

### M3 — Distribuição para Windows, Linux e macOS (estimativa: 1–2 semanas)

| ID | Entrega | Conclusão |
| --- | --- | --- |
| T-3.1 | Linux: `.desktop`, ícone, polkit policy, `.AppImage`, `.deb`, `.rpm` | AppImage executa em distro limpa |
| T-3.2 | macOS: `.app` universal (`Info.plist`, `.icns`), `.dmg` | Duplo clique abre o app |
| T-3.3 | Windows: `.exe` com ícone, instalador NSIS/MSI, driver quando aplicável | Instala e desinstala limpo |
| T-3.4 | Assinatura/notarização com segredos em CI (`wizard` para configurar) | macOS passa Gatekeeper; Windows sem SmartScreen em build assinada |
| T-3.5 | Release matrix: Linux x86_64/aarch64, Windows x86_64/arm64, macOS universal; `SHA256SUMS` + SBOM | Todos os artefatos na Release |
| T-3.6 | Docs de instalação por SO + troubleshooting por plataforma | Guia cobre os 3 SOs |

Blocos: T-3.1..T-3.3 independentes; T-3.4 depende dos três; T-3.5 após assinatura.

### M4 — Qualidade contínua, performance e observabilidade (estimativa: 1 semana)

| ID | Entrega | Conclusão |
| --- | --- | --- |
| T-4.1 | Repaint só sob evento; spinner animado apenas durante operação | CPU ocioso ≈ 0% |
| T-4.2 | Fonte CJK sob demanda; remover assets mortos | Binário reduzido (meta ≤ 15 MB) |
| T-4.3 | Log estruturado redigido no diretório de estado + rotação | Sem segredos no log |
| T-4.4 | Orçamentos: startup < 300 ms, conexão percebida < 1 s após auth | Medição no CI |
| T-4.5 | `code-review` Standards+Spec do diff completo e checklist de refactor | Nenhum P0/P1 aberto |

---

## 7. Segurança — ameaças e mitigações

| Ameaça | Mitigação | Ticket |
| --- | --- | --- |
| Injeção de argumentos via servidor/usuário | Validação estrita + `--` quando suportado + wrapper com whitelist | T-0.3, T-0.6 |
| Matar processo errado (PID reciclado) | `(pid, start_time)` + verificação de dono e cmdline | T-0.4 |
| Escrita fora do diretório (symlink em `/tmp`) | Diretório 0700 por usuário, `create_new`, sem seguir symlink | T-0.5 |
| Injeção de shell na elevação do macOS | Sem interpolação de string; helper ou argv estruturado | T-1.3 |
| Execução de script arbitrário como root | Wrapper fixo autorizado por polkit/helper; sem `--script` livre | T-0.6 |
| MITM / servidor trocado | Opção de pin `--servercert` e aviso de certificado | T-1.7 |
| Vazamento de senha | `zeroize`, stdin, sem log, sem salvar em perfil | Já existe; manter em T-4.3 |
| Texto de erro com dados sensíveis | Redigir host/usuário/cookies antes de copiar/logar | T-2.6 |

---

## 8. UI/UX — princípios e telas

Princípios (Clean Code + legibilidade + acessibilidade):

1. **Uma decisão por tela**: conectar é o caminho principal; avançado fica recolhido.
2. **Feedback imediato**: validação sob o campo, spinner no botão, estado do túnel sempre visível.
3. **Erro acionável**: mensagem curta + "o que fazer" + detalhes sob demanda.
4. **Nada de segredo na tela**: senha mascarada por padrão; sem eco em logs.
5. **Previsível no teclado**: Tab/Enter/Esc com comportamento consistente.

Telas/estados:

- **Conexão** (padrão): servidor, perfil, usuário, senha/certificado/SSO, botão primário.
- **Avançado** (colapsável): authgroup, pin de servidor, useragent, override de protocolo.
- **Conectado**: pílula de status, tempo de sessão, "Desconectar", "Reconectar".
- **Erro**: título humano, causa provável, "Copiar diagnóstico", "Tentar de novo".
- **Diagnóstico**: saída do `--doctor` e link para troubleshooting por SO.

---

## 9. Performance

- Remover repaint periódico ocioso; usar `request_repaint_after` apenas em operação.
- Carregar fonte CJK só quando o idioma exigir.
- Remover `assets/vpn-background.jpg`, `Inter-Regular.ttf`, `JetBrainsMono-Regular.ttf` (sem referência no código).
- Manter `lto`, `codegen-units=1`, `strip`; avaliar `panic="abort"` e medir tamanho.
- Metas: startup < 300 ms; memória ociosa < 80 MB; binário ≤ 15 MB; CPU ocioso ≈ 0%.

---

## 10. Distribuição — mudanças no pipeline

Baseado no `release.yml` atual (já gera tar.gz, zip, universal e SHA256SUMS),
faltam empacotamento instalável, ícones, assinatura e arquiteturas.

```yaml
# esboço — jobs adicionais
linux-packages:   # .desktop, ícone, polkit policy, AppImage, deb, rpm
windows-installer: # NSIS/MSI + ícone + driver opcional
macos-app:        # .app universal + .dmg + codesign + notarytool
sign:             # segredos via GitHub Actions (ver skill wizard)
release:          # SHA256SUMS + SBOM + notas por plataforma
```

Alvos finais:

| Plataforma | Artefatos |
| --- | --- |
| Linux | `*.AppImage`, `*.deb`, `*.rpm`, `*.tar.gz` (x86_64 e aarch64) |
| Windows | `*-setup.exe`, `*.msi` (x86_64 e arm64) |
| macOS | `*.app` (universal), `*.dmg`, `*.tar.gz` assinado/notarizado |

---

## 11. Estratégia de testes (tdd)

Costuras (seams) acordadas antes de escrever teste:

1. `ServerAddress::parse` / `openconnect_args` — puro, inclui casos de injeção.
2. `VpnBackend` com adaptadores falsos — fluxo conectar/desconectar/cancelar.
3. `StateStore`/`ProcessGuard` — PID reciclado, symlink, permissões.
4. `Catalog` — completude de todos os campos em todos os idiomas.
5. UI (`kittest`) — foco, Enter/Esc, validação inline, alternância de senha.
6. `--doctor` — relatório por SO.

Regras: red antes de green; uma fatia vertical por ciclo; sem teste acoplado a
implementação; refactor só na etapa de review.

---

## 12. Riscos e decisões abertas (para sessão de grilling)

| Risco | Impacto | Mitigação |
| --- | --- | --- |
| openconnect no Windows exige driver/script | Alto | Spike T-1.0 antes de comprometer cronograma |
| Helper privilegiado no macOS é trabalhoso | Alto | Fase 1 com fallback endurecido; helper em T-3.x |
| Assinatura exige certificados pagos | Médio | `wizard` para configurar; build não assinada documentada |
| Duplicação de i18n pode introduzir regressão | Baixo | Teste de completude + revisão |

Decisões a confirmar com o time antes de M1:

1. Embarcar `openconnect` nos instaladores ou exigir instalação?
2. Helper privilegiado permanente ou elevação por sessão?
3. Salvar perfis? Integrar keychain/keyring (opt-in)?
4. MFA/SSO entram no MVP ou em M1 avançado?
5. Manter FreeBSD no pipeline?
6. Ícone de bandeja/notificações no escopo?

---

## 13. Definição de pronto (global)

- `cargo fmt --check`, `cargo test --all-targets`, `cargo clippy -- -D warnings` verdes.
- Build release em Linux, Windows e macOS no CI, com smoke test do `--doctor`.
- Nenhum item P0/P1 aberto em §3.
- Instaladores assinados (ou limitação documentada) publicados na Release.
- `GLOSSARY.md`, spec e ADRs atualizados; `README` sem limitações obsoletas.

---

## 14. Próximos passos imediatos

1. Validar §12 (grilling) e congelar o escopo de M1.
2. Executar **T-0.3** (segurança de argumentos) e **T-0.4** (PID reuse) — corrigem risco real.
3. Rodar **T-1.0** (spike Windows) em paralelo, pois condiciona o cronograma.
4. Converter este plano em tickets no rastreador (`to-tickets`) e iniciar `tdd` por costura.
