//! Phase p01-configure: `--enable-multi-target` configure plumbing.
//!
//! Commit 1 introduces the per-port opt-in flag `multi_target_ready` in
//! config.gcc: documented, initialized to no, and set to yes for the three
//! prototype ports (i386, aarch64, m68k). Nothing reads it yet — the
//! upcoming --enable-multi-target configure option validates requested
//! secondary targets against it, and `=all`/bare enables every ready port.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct ConfigurePlumbing;

impl Phase for ConfigurePlumbing {
    fn id(&self) -> &'static str {
        "p01-configure"
    }

    fn title(&self) -> &'static str {
        "--enable-multi-target configure plumbing"
    }

    fn plan(&self, config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![multi_target_ready_commit(), enable_option_commit(config)])
    }
}

/// The configure.ac block implementing --enable-multi-target.
const CONFIGURE_AC_BLOCK: &str =
    include_str!("../../templates/gcc/snippets/p01-enable-multi-target.ac");

/// The install.texi documentation entry.
const INSTALL_TEXI_ENTRY: &str =
    include_str!("../../templates/gcc/snippets/p01-install-texi-entry.texi");

fn enable_option_commit(config: &Config) -> CommitPlan {
    // The representative triplet list feeding --enable-multi-target=all.
    let document_list = Edit::Anchored {
        file: "gcc/config.gcc".into(),
        anchor: Anchor::once(
            "p01c2-config-gcc-doc",
            "#\t\t\tDefaults to no.\n#\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p01-all-triples-doc.txt").to_string(),
        ),
    };
    let add_list = Edit::Anchored {
        file: "gcc/config.gcc".into(),
        anchor: Anchor::once("p01c2-config-gcc-list", "multi_target_ready=no\n"),
        operation: Operation::InsertAfter(
            "multi_target_all_triples=\"x86_64-pc-linux-gnu aarch64-unknown-linux-gnu m68k-unknown-linux-gnu\"\n"
                .to_string(),
        ),
    };

    let add_option = Edit::Anchored {
        file: "gcc/configure.ac".into(),
        anchor: Anchor::once(
            "p01c2-configure-ac-option",
            "# Say what files are being used for the output code and MD file.\n",
        ),
        operation: Operation::InsertBefore(CONFIGURE_AC_BLOCK.to_string()),
    };

    let document_option = Edit::Anchored {
        file: "gcc/doc/install.texi".into(),
        anchor: Anchor::once("p01c2-install-texi", "@item --enable-multiarch\n"),
        operation: Operation::InsertBefore(INSTALL_TEXI_ENTRY.to_string()),
    };

    let autoheader = config.autoconf269.replace("autoconf", "autoheader");
    let regenerate_configure = Edit::Command {
        working_directory: "gcc".into(),
        program: config.autoconf269.clone(),
        arguments: vec![],
    };
    let regenerate_config_in = Edit::Command {
        working_directory: "gcc".into(),
        program: autoheader,
        arguments: vec![],
    };

    let transform = Transform {
        edits: vec![
            document_list,
            add_list,
            add_option,
            document_option,
            regenerate_configure,
            regenerate_config_in,
        ],
        log: vec![
            LogEntry::new(
                "gcc/config.gcc",
                Some("multi_target_all_triples"),
                "New output variable listing one representative triplet per \
                 multi-target-ready port.",
            ),
            LogEntry::new(
                "gcc/configure.ac",
                None,
                "Add --enable-multi-target: canonicalize and validate the \
                 requested secondary targets against multi_target_ready, \
                 define ENABLE_MULTI_TARGET to their number and substitute \
                 multi_target_triples.",
            ),
            crate::changelog::regenerate_entry("gcc/configure"),
            crate::changelog::regenerate_entry("gcc/config.in"),
            LogEntry::new(
                "gcc/doc/install.texi",
                None,
                "Document --enable-multi-target.",
            ),
        ],
    };

    CommitPlan {
        slug: "p01-configure/02-enable-option".into(),
        title: "configure: Add --enable-multi-target".into(),
        body: vec![
            "The option accepts a comma-separated list of secondary target \
             triplets (or \"all\", also the meaning of the bare form, for \
             every multi-target-ready port). Each triplet is canonicalized \
             with config.sub and validated by sourcing config.gcc in a \
             subshell and checking multi_target_ready. The number of enabled \
             secondary targets lands in ENABLE_MULTI_TARGET (0 in the default \
             single-target configuration, keeping those builds unchanged) and \
             the list is substituted as multi_target_triples for use by the \
             upcoming build machinery."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}

fn multi_target_ready_commit() -> CommitPlan {
    let file = "gcc/config.gcc";

    // Documentation in the output-variables comment block.
    let document = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once(
            "p01-config-gcc-doc-block",
            "# The following variables are used in each case-construct to build up the\n\
             # outgoing variables:\n",
        ),
        operation: Operation::InsertBefore(
            include_str!("../../templates/gcc/snippets/p01-multi-target-ready-doc.txt")
                .to_string(),
        ),
    };

    // Initialization in the defaults block.
    let initialize = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once("p01-config-gcc-init", "target_gtfiles=\n"),
        operation: Operation::InsertAfter("multi_target_ready=no\n".to_string()),
    };

    // Prototype ports opt in (cpu_type case arms).
    let aarch64 = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once(
            "p01-config-gcc-aarch64",
            "aarch64*-*-*)\n\tcpu_type=aarch64\n",
        ),
        operation: Operation::InsertAfter("\tmulti_target_ready=yes\n".to_string()),
    };
    let i386 = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once(
            "p01-config-gcc-i386",
            "i[34567]86-*-* | x86_64-*-*)\n\tcpu_type=i386\n",
        ),
        operation: Operation::InsertAfter("\tmulti_target_ready=yes\n".to_string()),
    };
    let m68k = Edit::Anchored {
        file: file.into(),
        anchor: Anchor::once(
            "p01-config-gcc-m68k",
            "m68k-*-*)\n\textra_headers=math-68881.h\n",
        ),
        operation: Operation::InsertAfter("\tmulti_target_ready=yes\n".to_string()),
    };

    let transform = Transform {
        edits: vec![document, initialize, aarch64, i386, m68k],
        log: vec![LogEntry::new(
            file,
            Some("multi_target_ready"),
            "New output variable, documented and initialized to no; \
             set to yes for aarch64, i386 and m68k.",
        )],
    };

    CommitPlan {
        slug: "p01-configure/01-multi-target-ready".into(),
        title: "config.gcc: Add the multi_target_ready output variable".into(),
        body: vec![
            "Ports opt in to being buildable as a secondary target of a \
             multi-target compiler by setting multi_target_ready=yes in their \
             cpu_type entry. Nothing reads the variable yet; the upcoming \
             --enable-multi-target configure option will validate requested \
             secondary targets against it, and --enable-multi-target=all will \
             enable every ready port. The initial set covers the prototype \
             ports: aarch64, i386 and m68k."
                .to_string(),
        ],
        transforms: vec![transform],
        changes_artifacts: vec![],
        style_allowances: vec![],
    }
}
