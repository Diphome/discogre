fn main() {
    if let Err(e) = pkg_config::Config::new()
        .atleast_version("6.1")
        .probe("dvdread")
    {
        panic!(
            "libdvdread >= 6.1 introuvable ({e}).\n\
             Installez-la : Arch `pacman -S libdvdread`, \
             Debian/Ubuntu `apt install libdvdread-dev pkg-config`, \
             Fedora `dnf install libdvdread-devel`."
        );
    }
}
