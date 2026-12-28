#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Janela do instalador do Kalkan-RS. A gota da marca enche conforme a instalação anda.
//! `/S` instala sem janela (mais `/NOAUTOSTART`, `/NODESKTOP`, `/D=pasta`); dentro da pasta do programa,
//! como `remover.exe`, a mesma janela faz a remoção.
#[cfg(windows)]
mod janela;
#[cfg(windows)]
mod motor;

#[cfg(windows)]
fn main() {
    std::process::exit(janela::principal());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("O instalador com janela é só para Windows. No Linux, use o install.sh do pacote.");
    std::process::exit(1);
}
