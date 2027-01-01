<div align="center">

# Bock Bar

**Uma barra superior de atalhos ultra-leve e nativa (Win32) para Windows 10/11 — escrita em Rust puro.**

Zero anúncios. Zero telemetria. Zero WebView. Zero peso extra.

[![Licença: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Plataforma](https://img.shields.io/badge/Platform-Windows%2010%20%7C%2011-0078D4?logo=windows&logoColor=white)](https://github.com/naytonsan/bock-bar/releases/latest)
[![Feito em Rust](https://img.shields.io/badge/Built%20with-Rust-DEA584?logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Release](https://img.shields.io/github/v/release/naytonsan/bock-bar?color=2ea44f&label=Release)](https://github.com/naytonsan/bock-bar/releases/latest)
[![CI](https://github.com/naytonsan/bock-bar/actions/workflows/ci.yml/badge.svg)](https://github.com/naytonsan/bock-bar/actions/workflows/ci.yml)
[![Privacidade](https://img.shields.io/badge/Telemetry-None-success)](#por-que-usar-o-bock-bar)

[English](README.md) | **Português (BR)**

</div>

<p align="center">
  <img src="assets/preview.png" alt="Bock Bar em execução na borda superior do Windows 11" width="100%" />
</p>

---

## Por que usar o Bock Bar?

A maioria das barras e docks para Windows traz contas obrigatórias, banners, telemetria ou usa WebView/Electron — consumindo centenas de megabytes de RAM só para abrir alguns atalhos.

O **Bock Bar** faz uma única coisa e faz bem feito: coloca seus ícones de atalho favoritos centralizados no topo da tela, de forma limpa e instantânea.

| Métrica | Bock Bar |
| :--- | :--- |
| **Tamanho do executável** | **~1,45 MB** (único `.exe` portátil, inclui gerador PNG/SVG → `.ico`) |
| **Consumo de memória** | **~25 MB** de RAM |
| **Tecnologia** | Rust puro + Win32 API nativa (sem WebView / Electron) |
| **Acesso à internet** | **Nenhum** — 100% offline |
| **Propagandas / Telemetria / Conta** | **Nenhum** |
| **Licença** | Grátis e Código Aberto (**MIT**) |

---

## Recursos

- **Pastas portáteis `Atalhos` e `ico`** — todo `.lnk`/`.url` arrastado é copiado para `Atalhos\` ao lado do `BockBar.exe` (e `.exe`/pastas ganham um `.lnk` leve), assim você pode apagar os atalhos da Área de Trabalho sem quebrar nada. Se o `.exe` estiver em pasta sem escrita, usa `%APPDATA%\BockBar\`.
- **Gerador de `.ico` (PNG / SVG) embutido** — botão direito → **Gerar ícone (.ico)...** abre uma janela nativa que gera `.ico` de 6 camadas no padrão Windows 11 (`256, 64, 48, 32, 24, 16 px`, 32-bit RGBA, margem opcional de 10%) na pasta `ico\`.
- **Troca direta de ícone por atalho** — clique direito em qualquer ícone → **Alterar ícone (PNG/SVG/ICO)...** converte e aplica na hora (inclusive gravando no próprio `.lnk`).
- **Proteção contra atalhos quebrados** — itens ausentes exibem um ícone `!` visível em vez de buracos invisíveis, com opção **Limpar atalhos quebrados** no menu.
- **Ícones limpos sem seta de atalho** — extrai o ícone base em 48×48 diretamente da *System Image List* do Windows (`SHGFI_SYSICONINDEX` + `IImageList::GetIcon`), sem a seta de overlay dos arquivos `.lnk`.
- **Fixa no topo ou Auto-ocultar** — reserva espaço na borda superior via `SHAppBarMessage` para que janelas maximizadas fiquem abaixo da barra, ou recolhe para uma faixa invisível de 3px que reaparece ao encostar o mouse.
- **Visual minimalista** — exibe apenas os ícones dos seus atalhos centralizados, sem botão `+` nem poluição visual.
- **Arrastar e soltar + reordenar** — solte `.exe`, `.lnk`, `.url`, pastas ou arquivos direto na barra e arraste os ícones horizontalmente para organizar.
- **Tema nativo e HiDPI** — acompanha automaticamente o modo claro/escuro do Windows 11 (`AppsUseLightTheme`) e escala com nitidez em qualquer monitor.
- **Iniciar com o Windows** — grava em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` (ativável/desativável pelo menu de contexto, sem precisar de administrador).
- **Configuração simples em JSON** — salva atomicamente em `%APPDATA%\BockBar\config.json`.
- **Instância única** — impede que duas barras abram ao mesmo tempo.

---

## Download e Uso Rápido

1. Baixe o **`BockBar.exe`** na [**última Release**](https://github.com/naytonsan/bock-bar/releases/latest).
2. Coloque o arquivo na pasta que preferir (ex.: `C:\Tools\BockBar\BockBar.exe`).
3. Dê um duplo clique em **`BockBar.exe`** — sem instalador, sem admin e sem janela de console.
4. Arraste qualquer programa, atalho `.lnk`, arquivo ou pasta para a barra no topo.

> **Dica:** na primeira execução, o Bock Bar ativa automaticamente **Iniciar com o Windows** apontando para o local atual. Você pode desativar quando quiser em botão direito → **Iniciar com o Windows**.

---

## Como usar

| Ação | Resultado |
| :--- | :--- |
| **Arrastar e soltar** na barra | Adiciona programas, atalhos (`.lnk`), URLs, pastas ou arquivos |
| **Clique esquerdo** no ícone | Abre o item via Windows Shell |
| **Arrastar** um ícone para os lados | Reordena os ícones (uma linha azul mostra onde vai soltar) |
| **Passar o mouse** sobre o ícone | Exibe tooltip nativo com o nome |
| **Clique direito** na barra ou ícone | Abre o menu (Abrir, Alterar ícone, Abrir local do arquivo, Mover, Remover, Adicionar atalho, Gerar `.ico`, Limpar atalhos quebrados, Fixa / Auto-ocultar, Iniciar com o Windows, Abrir pastas `Atalhos` / `ico` / configuração, Sair) |

---

## Compilar a partir do código-fonte

Requer [Rust](https://rustup.rs/) (stable). Não exige bibliotecas C/C++ externas.

### Toolchain GNU (não precisa instalar Visual Studio Build Tools)

```powershell
rustup default stable-x86_64-pc-windows-gnu
cargo test --locked
cargo build --release --locked
```

### Toolchain MSVC

```powershell
cargo test --locked
cargo build --release --locked
```

O executável otimizado é gerado em `target\release\bock-bar.exe`.

---

## Arquitetura

| Módulo | Responsabilidade |
| :--- | :--- |
| [`src/main.rs`](src/main.rs) | Mutex de instância única, DPI Per-Monitor v2, COM, sincronização de autostart e loop Win32 |
| [`src/bar_window.rs`](src/bar_window.rs) | Ciclo de vida da janela, drag-and-drop, tooltips, timer de auto-ocultar e ações do menu |
| [`src/appbar_docking.rs`](src/appbar_docking.rs) | Reserva de espaço no topo (`SHAppBarMessage`) e faixa de disparo do modo auto-ocultar |
| [`src/bar_renderer.rs`](src/bar_renderer.rs) | Renderização GDI double-buffered sem flicker e indicador de soltar |
| [`src/bar_layout.rs`](src/bar_layout.rs) | Layout DPI-aware, hit-testing e reordenação (com testes unitários) |
| [`src/shell_icons.rs`](src/shell_icons.rs) | Extração de ícones limpos (`IImageList`), carregamento de `.ico` customizado, cache RAII e diálogos |
| [`src/portable_storage.rs`](src/portable_storage.rs) | Pastas portáteis `Atalhos\` e `ico\`, criação/edição de `.lnk` e caminhos relativos (com testes unitários) |
| [`src/ico_generator.rs`](src/ico_generator.rs) | Conversor Rust puro PNG e SVG → `.ico` Windows 11 de 6 camadas com margem de 10% (com testes unitários) |
| [`src/ico_dialog.rs`](src/ico_dialog.rs) | Janela nativa Win32 com drag-and-drop para gerar `.ico` de PNG/SVG |
| [`src/shortcut_config.rs`](src/shortcut_config.rs) | Persistência atômica em `%APPDATA%\BockBar\config.json`, deduplicação e limpeza de quebrados (com testes unitários) |
| [`src/context_menu.rs`](src/context_menu.rs) | Menu de contexto nativo em português |
| [`src/windows_autostart.rs`](src/windows_autostart.rs) | Leitura e escrita em `HKCU\...\Run` com caminhos entre aspas (com testes unitários) |
| [`src/windows_theme.rs`](src/windows_theme.rs) | Detecção de modo claro/escuro do Windows 11 e paletas de cores |

---

## Configuração

O arquivo fica em `%APPDATA%\BockBar\config.json`:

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

Valores aceitos em `mode`: `"Docked"` (reserva espaço no topo) ou `"AutoHide"` (recolhe para uma faixa de 3px no topo; aguarda `autohide_show_delay_ms` — padrão `500` ms — antes de abrir para evitar acionamentos acidentais).

---

## Contribuições

Sugestões, correções e pull requests são muito bem-vindos! Abra uma [issue](https://github.com/naytonsan/bock-bar/issues) ou envie um PR.

## Licença

Distribuído sob a [**Licença MIT**](LICENSE). Gratuito para todos usarem, modificarem e compartilharem.
