//! Pengganti `dlltool.exe` untuk toolchain `x86_64-pc-windows-gnu`.
//!
//! `dlltool` bawaan rustup butuh `as.exe`, yang tidak ikut dipaketkan. Program ini
//! menerjemahkan argumen rustc ke `lld-link /lib`, yang sudah ada di toolchain.
//! Tidak diperlukan pada toolchain MSVC atau bila MinGW lengkap terpasang.

use std::{env, fs, path::PathBuf, process::{Command, exit}};

fn main() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let value = |flag: &str| {
        args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| {
            eprintln!("dlltool-shim: argumen {flag} tidak ada");
            exit(2)
        })
    };
    let (def, dll, lib, machine) = (value("-d"), value("-D"), value("-l"), value("-m"));
    if machine != "i386:x86-64" {
        eprintln!("dlltool-shim: hanya mendukung x86-64");
        exit(2);
    }

    // rustc mengirim nama DLL lewat `-D`, bukan di dalam .def. Tanpa baris LIBRARY,
    // tabel impor hasilnya tidak punya nama DLL dan program crash saat memanggilnya.
    let body = fs::read_to_string(&def).expect("berkas .def tidak terbaca");
    let mut named = PathBuf::from(&def);
    named.set_extension("named.def");
    fs::write(&named, format!("LIBRARY \"{}\"\n{body}\n", dll.to_string_lossy())).expect("gagal menulis .def");

    let sysroot = Command::new(env::var_os("RUSTC").unwrap_or("rustc".into()))
        .args(["--print", "sysroot"])
        .output()
        .expect("rustc tidak ditemukan");
    let lld = PathBuf::from(String::from_utf8_lossy(&sysroot.stdout).trim())
        .join("lib/rustlib/x86_64-pc-windows-gnu/bin/gcc-ld/lld-link.exe");

    let join = |prefix: &str, path: &std::ffi::OsStr| {
        let mut s = std::ffi::OsString::from(prefix);
        s.push(path);
        s
    };
    let status = Command::new(&lld)
        .arg("/lib")
        .arg(join("/def:", named.as_os_str()))
        .arg(join("/out:", &lib))
        .args(["/machine:x64", "/nologo"])
        .status()
        .unwrap_or_else(|e| {
            eprintln!("dlltool-shim: gagal menjalankan {}: {e}", lld.display());
            exit(2)
        });
    exit(status.code().unwrap_or(1));
}
