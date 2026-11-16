use clap::{Parser, Subcommand};
use discogre_config::Config;
use discogre_detect::OpticalDrive;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "discogre", version, about = "Dévore vos disques — rip DVD, Blu-ray et CD audio")]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Chemin du lecteur optique
    #[arg(short, long, default_value = "/dev/sr0")]
    device: String,

    /// Profil d'encodage
    #[arg(short, long)]
    profile: Option<String>,

    /// Dossier de sortie
    #[arg(short, long)]
    output: Option<String>,

    /// Mode verbeux
    #[arg(short, long, action = clap::ArgAction::Count)]
    verbose: u8,
}

#[derive(Subcommand)]
enum Commands {
    /// Ripper le disque inséré
    Rip {
        /// Titre ou piste spécifique à extraire
        #[arg(short, long)]
        title: Option<u32>,
    },
    /// Afficher les informations du disque
    Info,
    /// Gérer la configuration
    Config {
        /// Afficher la configuration actuelle
        #[arg(long)]
        show: bool,
        /// Ouvrir le fichier de configuration dans l'éditeur
        #[arg(long)]
        edit: bool,
        /// Créer la configuration par défaut
        #[arg(long)]
        init: bool,
    },
    /// Lancer l'interface TUI interactive
    Tui,
    /// Scanner les lecteurs optiques disponibles
    Drives,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    let filter = match cli.verbose {
        0 => "discogre=info",
        1 => "discogre=debug",
        _ => "discogre=trace",
    };
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(filter))
        .init();

    let config = Config::load(&Config::config_path()).unwrap_or_default();

    match cli.command {
        Some(Commands::Drives) => {
            let drives = OpticalDrive::scan();
            if drives.is_empty() {
                println!("Aucun lecteur optique détecté.");
            } else {
                for drive in &drives {
                    println!(
                        "  {} — {} {}",
                        drive.path.display(),
                        drive.vendor,
                        drive.model
                    );
                }
            }
        }
        Some(Commands::Info) => {
            println!("Analyse du disque dans {} ...", cli.device);
            todo!("Phase 1 : détection + affichage info disque")
        }
        Some(Commands::Rip { title }) => {
            println!("Rip depuis {} ...", cli.device);
            if let Some(t) = title {
                println!("  Titre/piste : {t}");
            }
            todo!("Phase 1 : pipeline de rip")
        }
        Some(Commands::Config { show, edit, init }) => {
            if init {
                let path = Config::config_path();
                config.save(&path)?;
                println!("Configuration créée : {}", path.display());
            } else if show {
                let content = toml::to_string_pretty(&config)?;
                println!("{content}");
            } else if edit {
                let path = Config::config_path();
                let editor = std::env::var("EDITOR").unwrap_or_else(|_| "nano".to_string());
                std::process::Command::new(&editor).arg(&path).status()?;
            } else {
                println!("Utilisez --show, --edit ou --init");
            }
        }
        Some(Commands::Tui) => {
            #[cfg(feature = "tui")]
            {
                println!("Lancement de l'interface TUI...");
                todo!("Phase 1 : TUI ratatui")
            }
            #[cfg(not(feature = "tui"))]
            {
                anyhow::bail!("discogre a été compilé sans support TUI. Recompilez avec --features tui");
            }
        }
        None => {
            println!("discogre — Dévore vos disques");
            println!();
            let drives = OpticalDrive::scan();
            if drives.is_empty() {
                println!("Aucun lecteur optique détecté.");
                println!("Utilisez --help pour voir les options.");
            } else {
                println!("Lecteurs détectés :");
                for drive in &drives {
                    println!(
                        "  {} — {} {}",
                        drive.path.display(),
                        drive.vendor,
                        drive.model
                    );
                }
                println!();
                println!("Insérez un disque ou lancez : discogre rip");
            }
        }
    }

    Ok(())
}
