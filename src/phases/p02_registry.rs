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
        Ok(vec![skeleton_commit(), this_target_backend_commit()])
    }
}

/// Commit 2: the `this_target_backend` access point. Multi-target builds get
/// a real pointer installed at activation; single-target builds compile it to
/// the address of the sole descriptor (a constant — zero cost), following the
/// `this_target_recog`/`default_target_recog` precedent from target-globals.
fn this_target_backend_commit() -> CommitPlan {
    let declare = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once("p02c2-backend-h-end", "};\n\n#endif\n"),
        operation: Operation::Replace(
            "};\n\
             \n\
             /* The descriptor of the configured target.  */\n\
             extern const struct target_backend default_target_backend;\n\
             \n\
             #if ENABLE_MULTI_TARGET\n\
             /* The backend the compiler is currently addressing; installed when\n\
             \x20  a target is activated.  */\n\
             extern const struct target_backend *this_target_backend;\n\
             #else\n\
             /* A single-target build only ever addresses the configured\n\
             \x20  target.  */\n\
             #define this_target_backend (&default_target_backend)\n\
             #endif\n\
             \n\
             #endif\n"
                .to_string(),
        ),
    };

    let define = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p02c2-registry-cc-definition",
            "static const struct target_backend primary_target_backend =\n\
             {\n\
             \x20 TARGET_BACKEND_PRIMARY_TRIPLE,\n\
             \x20 &targetm\n\
             };\n",
        ),
        operation: Operation::Replace(
            "const struct target_backend default_target_backend =\n\
             {\n\
             \x20 TARGET_BACKEND_PRIMARY_TRIPLE,\n\
             \x20 &targetm\n\
             };\n\
             \n\
             #if ENABLE_MULTI_TARGET\n\
             /* The backend the compiler is currently addressing.  */\n\
             const struct target_backend *this_target_backend\n\
             \x20 = &default_target_backend;\n\
             #endif\n"
                .to_string(),
        ),
    };

    let reference = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once("p02c2-registry-cc-array", "  &primary_target_backend\n"),
        operation: Operation::Replace("  &default_target_backend\n".to_string()),
    };

    let transform = Transform {
        edits: vec![declare, define, reference],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("default_target_backend"),
                "Declare.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("this_target_backend"),
                "New: a pointer in multi-target builds, the address of \
                 default_target_backend otherwise.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Rename from primary_target_backend; make extern.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("this_target_backend"),
                "New.",
            ),
        ],
    };

    CommitPlan {
        slug: "p02-registry/02-this-target-backend".into(),
        title: "Add this_target_backend".into(),
        body: vec![
            "Core code will reach per-target state through \
             this_target_backend. In multi-target builds it is a real \
             pointer, installed when a target is activated; in the default \
             single-target configuration it compiles to the address of the \
             sole descriptor, so consumers cost nothing. This follows the \
             this_target_recog/default_target_recog precedent from \
             target-globals."
                .to_string(),
        ],
        transforms: vec![transform],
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
