//! Phase p02-registry: the target-backend descriptor and registry skeleton.
//!
//! Commit 1 adds gcc/target-backend.h (the descriptor structure),
//! gcc/target-registry.{h,cc} (the registry, holding the configured
//! target's descriptor), and wires target-registry.o into the build with
//! the primary triplet passed as a compile-time string.  The registry is
//! built and linked in every configuration — including default
//! single-target builds, where it is dormant — so the code is
//! link-tested from day one.  Core consumers arrive with later phases.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct RegistrySkeleton;

impl Phase for RegistrySkeleton {
    fn id(&self) -> &'static str {
        "p02-registry"
    }

    fn title(&self) -> &'static str {
        "target-backend descriptor and registry skeleton"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![skeleton_commit()])
    }
}

fn skeleton_commit() -> CommitPlan {
    let new_backend_header = Edit::NewFile {
        path: "gcc/target-backend.h".into(),
        contents: include_str!("../../templates/gcc/target-backend.h").to_string(),
    };
    let new_registry_header = Edit::NewFile {
        path: "gcc/target-registry.h".into(),
        contents: include_str!("../../templates/gcc/target-registry.h").to_string(),
    };
    let new_registry_source = Edit::NewFile {
        path: "gcc/target-registry.cc".into(),
        contents: include_str!("../../templates/gcc/target-registry.cc").to_string(),
    };

    // The registry goes into BACKEND (like main.o), not OBJS: members of
    // libbackend.a that nothing references are dropped by the linker, and
    // the registry must be present in every compiler binary.
    let add_object = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p02-makefile-backend",
            "BACKEND = $(EXTRA_BACKEND_OBJS) libbackend.a main.o libcommon-target.a \\\n",
        ),
        operation: Operation::Replace(
            "BACKEND = $(EXTRA_BACKEND_OBJS) libbackend.a main.o target-registry.o \\\n\
             \tlibcommon-target.a \\\n"
                .to_string(),
        ),
    };
    let add_flags = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p02-makefile-cflags",
            "CFLAGS-gcc.o += $(DRIVER_DEFINES) -DBASEVER=$(BASEVER_s)\n",
        ),
        operation: Operation::InsertBefore(
            "CFLAGS-target-registry.o += \
             -DTARGET_BACKEND_PRIMARY_TRIPLE=\"\\\"$(target)\\\"\"\n"
                .to_string(),
        ),
    };

    let add_to_host_objects = Edit::Anchored {
        file: "gcc/Makefile.in".into(),
        anchor: Anchor::once(
            "p02-makefile-host-objs",
            "  $(OBJS-libcommon-target) main.o c-family/cppspec.o \\\n",
        ),
        operation: Operation::Replace(
            "  $(OBJS-libcommon-target) main.o target-registry.o \\\n\
             \x20 c-family/cppspec.o \\\n"
                .to_string(),
        ),
    };

    let transform = Transform {
        edits: vec![
            new_backend_header,
            new_registry_header,
            new_registry_source,
            add_object,
            add_to_host_objects,
            add_flags,
        ],
        log: vec![
            LogEntry::new("gcc/target-backend.h", None, "New file."),
            LogEntry::new("gcc/target-registry.h", None, "New file."),
            LogEntry::new("gcc/target-registry.cc", None, "New file."),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("BACKEND"),
                "Add target-registry.o so every compiler binary links the \
                 registry.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("ALL_HOST_BACKEND_OBJS"),
                "Add target-registry.o.",
            ),
            LogEntry::new(
                "gcc/Makefile.in",
                Some("CFLAGS-target-registry.o"),
                "Pass the configured triplet as TARGET_BACKEND_PRIMARY_TRIPLE.",
            ),
        ],
    };

    CommitPlan {
        slug: "p02-registry/01-skeleton".into(),
        title: "Add the target-backend descriptor and registry".into(),
        body: vec![
            "A target_backend describes one target built into the compiler: \
             for now its canonical triplet and its hook vector. The registry \
             holds the configured target's descriptor and offers lookup by \
             triplet; multi-target builds will register the descriptors of \
             the enabled secondary targets alongside it. The registry is \
             compiled and linked in every configuration so it stays \
             link-tested, but nothing consumes it yet — core code is \
             converted to reach target-specific state through the descriptor \
             in later patches."
                .to_string(),
        ],
        transforms: vec![transform],
    }
}
