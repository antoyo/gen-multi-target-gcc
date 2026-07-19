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

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![multi_target_ready_commit()])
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
            "#  multi_target_ready\tSet to yes if the port can be included as a\n\
             #\t\t\tsecondary target of a multi-target compiler.\n\
             #\t\t\tDefaults to no.\n\
             #\n"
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
    }
}
