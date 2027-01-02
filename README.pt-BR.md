<div align="center">

# Bock Bar

**Barra superior de atalhos minimalista e ultra-leve para Windows 10/11.**  
Rust puro e Win32 nativo — zero anúncios, zero telemetria, zero WebView.

<br />

[![Baixar BockBar.exe](https://img.shields.io/badge/⬇_Baixar_BockBar.exe-Grátis_para_Windows_10%2F11-2ea44f?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/naytonsan/bock-bar/releases/latest/download/BockBar.exe)
&nbsp;
[![Notas da Versão](https://img.shields.io/badge/Notas_da_Versão-Última-24292f?style=for-the-badge&logo=github&logoColor=white)](https://github.com/naytonsan/bock-bar/releases/latest)

<br />

[![Release](https://img.shields.io/github/v/release/naytonsan/bock-bar?style=flat-square&color=2ea44f&label=release)](https://github.com/naytonsan/bock-bar/releases/latest)
[![Tamanho](https://img.shields.io/badge/tamanho-~1.45_MB-0078D4?style=flat-square)](#por-que-usar-o-bock-bar)
[![Feito em Rust](https://img.shields.io/badge/rust-win32_puro-DEA584?style=flat-square&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![CI](https://img.shields.io/github/actions/workflow/status/naytonsan/bock-bar/ci.yml?style=flat-square&label=ci)](https://github.com/naytonsan/bock-bar/actions/workflows/ci.yml)
[![Licença: MIT](https://img.shields.io/badge/licença-MIT-blue?style=flat-square)](LICENSE)
[![Telemetria](https://img.shields.io/badge/telemetria-nenhuma-success?style=flat-square)](#por-que-usar-o-bock-bar)

[English](README.md) &nbsp;·&nbsp; **Português (BR)**

</div>

<br />

<p align="center">
  <img src="assets/preview.png" alt="Bock Bar em execução na borda superior do Windows 11" width="100%" />
</p>

---

## Como começar em 3 passos

1. **Baixe** o [`BockBar.exe`](https://github.com/naytonsan/bock-bar/releases/latest/download/BockBar.exe) *(download direto em 1 clique — sempre baixa a versão mais recente)*.
2. **Execute** na pasta onde quiser deixar — sem instalador, sem administrador e sem janela de console.
3. **Arraste e solte** seus programas, atalhos `.lnk`, URLs, arquivos ou pastas direto na barra do topo.

> [!TIP]
> Na primeira execução, a opção **Iniciar com o Windows** já é ativada automaticamente para a pasta atual. Você pode ligar ou desligar quando quiser em **Botão direito → Iniciar com o Windows**.

> [!NOTE]
> Todo atalho arrastado é copiado com segurança para a pasta portátil **`Atalhos\`** ao lado do `BockBar.exe` — você pode apagar os atalhos da Área de Trabalho sem quebrar a barra. Se estiver em uma pasta sem permissão de escrita, o Bock Bar usa `%APPDATA%\BockBar\`.

---

## Por que usar o Bock Bar?

A maioria das barras e docks para Windows traz contas, banners, telemetria ou WebView/Electron pesados só para abrir alguns atalhos. O **Bock Bar** faz uma única coisa: rápido, limpo e 100% privado.

| | Bock Bar |
| :--- | :--- |
| **Executável** | **~1,45 MB** único `.exe` portátil (inclui motor PNG/SVG → `.ico`) |
| **Memória** | **~25 MB** de RAM |
| **Tecnologia** | Rust puro + Win32 API nativa (sem WebView / Electron) |
| **Rede** | **100% offline** — zero requisições |
| **Privacidade** | **Zero anúncios, zero telemetria, zero contas** |
| **Licença** | Grátis e Código Aberto (**MIT**) |

---

## Recursos

- **Ícones limpos sem seta de atalho** — extrai o ícone base em 48×48 diretamente da *System Image List* do Windows (`SHGFI_SYSICONINDEX` + `IImageList::GetIcon`), sem a seta de overlay dos arquivos `.lnk`.
- **Fixa no topo ou Auto-ocultar inteligente** — reserva espaço na borda superior via `SHAppBarMessage` para que janelas maximizadas fiquem abaixo da barra, ou recolhe para uma faixa invisível de 3px com **delay de 500 ms** para evitar aberturas por esbarrão acidental.
- **Minimalista e sem poluição** — exibe apenas seus ícones centralizados (sem botão `+`, sem widgets extras).
- **Pastas portáteis `Atalhos\` e `ico\`** — guarda seus atalhos e ícones personalizados ao lado do `BockBar.exe`, usando caminhos relativos.
- **Gerador de `.ico` (PNG / SVG) embutido** — botão direito → **Gerar ícone (.ico)...** converte PNG ou SVG em `.ico` de 6 camadas no padrão Windows 11 (`256, 64, 48, 32, 24, 16 px`, 32-bit RGBA) com **auto-recorte (*auto-trim*)** para manter o mesmo tamanho visual dos ícones nativos.
- **Troca direta de ícone por atalho** — clique direito em qualquer ícone → **Alterar ícone (PNG/SVG/ICO)...** converte e aplica na hora (inclusive gravando no próprio `.lnk`).
- **Tema nativo e HiDPI** — acompanha automaticamente o modo claro/escuro do Windows 11 (`AppsUseLightTheme`) e escala com nitidez em cada monitor.
- **Proteção contra atalhos quebrados** — itens ausentes exibem um ícone `!` visível em vez de buracos vazios, com limpeza em 1 clique.
- **Instância única** — impede barras duplicadas na inicialização ou ao abrir novamente.

---

## Como usar

| Ação | Resultado |
| :--- | :--- |
| **Arrastar e soltar** na barra | Copia `.lnk`/`.url` (ou cria um `.lnk` leve para `.exe`/pastas) dentro de `Atalhos\` |
| **Clique esquerdo** no ícone | Abre o item via Windows Shell |
| **Arrastar** um ícone para os lados | Reordena os ícones (uma linha azul indica onde vai soltar) |
| **Passar o mouse** sobre o ícone | Exibe tooltip nativo com o nome |
| **Clique direito** na barra ou ícone | Abrir · Alterar ícone · Abrir local do arquivo · Mover · Remover · Adicionar atalho · Gerar `.ico` · Limpar quebrados · Fixa / Auto-ocultar · Iniciar com o Windows · Abrir pastas `Atalhos` / `ico` / configuração · Sair |

---

<details>
<summary><b>⚙️ Configuração (<code>config.json</code>)</b></summary>

<br />

As configurações ficam salvas atomicamente em `%APPDATA%\BockBar\config.json`:

```json
{
  "mode": "Docked",
  "icon_size": 28,
  "bar_height": 44,
  "start_with_windows": true,
  "autohide_show_delay_ms": 500,
  "shortcuts": []
}
```

- `mode`: `"Docked"` (reserva espaço no topo) ou `"AutoHide"` (recolhe para uma faixa de 3px no topo).
- `autohide_show_delay_ms`: tempo de espera antes de abrir no modo Auto-ocultar (`0–3000` ms, padrão `500`).

</details>

<details>
<summary><b>🛠️ Compilar a partir do código-fonte e CLI</b></summary>

<br />

Requer [Rust](https://rustup.rs/) (stable). Não exige bibliotecas C/C++ externas.

**Toolchain GNU (não precisa instalar Visual Studio Build Tools):**
```powershell
rustup default stable-x86_64-pc-windows-gnu
cargo test --locked
cargo build --release --locked
```

**Toolchain MSVC:**
```powershell
cargo test --locked
cargo build --release --locked
```

O executável otimizado é gerado em `target\release\bock-bar.exe`.

**Conversão opcional de `.ico` pela linha de comando:**
```powershell
BockBar.exe --gen-ico entrada.svg saida.ico
```

</details>

<details>
<summary><b>📁 Arquitetura</b></summary>

<br />

| Módulo | Responsabilidade |
| :--- | :--- |
| [`src/main.rs`](src/main.rs) | Mutex de instância única, DPI Per-Monitor v2, COM, migração de atalhos, CLI `--gen-ico`, loop Win32 |
| [`src/bar_window.rs`](src/bar_window.rs) | Ciclo de vida da janela, drag-and-drop, tooltips, timers de auto-ocultar/delay e menu |
| [`src/appbar_docking.rs`](src/appbar_docking.rs) | Reserva de espaço no topo (`SHAppBarMessage`) e faixa de disparo do modo auto-ocultar |
| [`src/bar_renderer.rs`](src/bar_renderer.rs) | Renderização GDI double-buffered sem flicker, indicador de soltar e badge `!` |
| [`src/bar_layout.rs`](src/bar_layout.rs) | Layout DPI-aware, hit-testing e reordenação (com testes unitários) |
| [`src/portable_storage.rs`](src/portable_storage.rs) | Pastas portáteis `Atalhos\` e `ico\`, criação/edição de `.lnk` e caminhos relativos (com testes unitários) |
| [`src/ico_generator.rs`](src/ico_generator.rs) | Conversor Rust puro PNG e SVG → `.ico` de 6 camadas com auto-trim e margem opcional de 6% (com testes unitários) |
| [`src/ico_dialog.rs`](src/ico_dialog.rs) | Janela nativa Win32 com drag-and-drop para gerar `.ico` de PNG/SVG |
| [`src/shell_icons.rs`](src/shell_icons.rs) | Extração de ícones limpos (`IImageList`), carregamento de `.ico` customizado, cache RAII e diálogos |
| [`src/shortcut_config.rs`](src/shortcut_config.rs) | Persistência atômica do JSON, deduplicação e limpeza de atalhos quebrados (com testes unitários) |
| [`src/context_menu.rs`](src/context_menu.rs) | Menu de contexto nativo em português |
| [`src/windows_autostart.rs`](src/windows_autostart.rs) | Leitura e escrita em `HKCU\...\Run` com caminhos entre aspas (com testes unitários) |
| [`src/windows_theme.rs`](src/windows_theme.rs) | Detecção de modo claro/escuro do Windows 11 e paletas de cores |

</details>

---

<div align="center">

Contribuições, sugestões e correções são muito bem-vindas! Abra uma [issue](https://github.com/naytonsan/bock-bar/issues) ou envie um PR.  
Distribuído sob a [**Licença MIT**](LICENSE) — gratuito para todos usarem, modificarem e compartilharem.

<br />

[![Baixar BockBar.exe](https://img.shields.io/badge/⬇_Baixar_Última_Versão_do_BockBar.exe-2ea44f?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/naytonsan/bock-bar/releases/latest/download/BockBar.exe)

</div>
