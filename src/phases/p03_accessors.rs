//! Phase p03-accessors: route core consumers of generated tables through
//! the backend descriptor.
//!
//! Commit 1 covers insn_data: the descriptor gains an insn_data field, and
//! recog.h redefines the identifier for core translation units of
//! multi-target builds so every existing use addresses the active target's
//! table — with zero churn at the use sites and zero cost when disabled
//! (the macro is only defined under ENABLE_MULTI_TARGET). Target code
//! (IN_TARGET_CODE) and the generated definition itself keep the underlying
//! array in scope.

use crate::config::Config;
use crate::engine::anchor::{Anchor, Operation};
use crate::engine::{Edit, LogEntry, Transform};
use crate::error::Result;
use crate::phases::{CommitPlan, Phase};

pub struct Accessors;

impl Phase for Accessors {
    fn id(&self) -> &'static str {
        "p03-accessors"
    }

    fn title(&self) -> &'static str {
        "Core consumers through the backend descriptor"
    }

    fn plan(&self, _config: &Config) -> Result<Vec<CommitPlan>> {
        Ok(vec![insn_data_commit()])
    }
}

fn insn_data_commit() -> CommitPlan {
    // Forward declaration next to the existing one.
    let forward_declare = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once("p03-backend-h-forward", "struct gcc_target;\n"),
        operation: Operation::InsertAfter("struct insn_data_d;\n".to_string()),
    };

    // The descriptor field, after the hook vector.
    let add_field = Edit::Anchored {
        file: "gcc/target-backend.h".into(),
        anchor: Anchor::once(
            "p03-backend-h-field",
            "  /* The backend's target hook vector.  */\n  struct gcc_target *target_vector;\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-backend-h-insn-data.h").to_string(),
        ),
    };

    // recog.h: make the descriptor types visible, then route core uses.
    let include_backend = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once("p03-recog-h-include", "#define GCC_RECOG_H\n"),
        operation: Operation::InsertAfter("\n#include \"target-backend.h\"\n".to_string()),
    };
    let route_core_uses = Edit::Anchored {
        file: "gcc/recog.h".into(),
        anchor: Anchor::once(
            "p03-recog-h-extern",
            "extern const struct insn_data_d insn_data[];\n",
        ),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-recog-h-insn-data-macro.h")
                .to_string(),
        ),
    };

    // The registry captures the underlying table into the descriptor.
    let add_includes = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once(
            "p03-registry-includes",
            "#include \"coretypes.h\"\n#include \"target.h\"\n",
        ),
        operation: Operation::Replace(
            "#include \"coretypes.h\"\n\
             #include \"backend.h\"\n\
             #include \"rtl.h\"\n\
             #include \"insn-config.h\"\n\
             #include \"recog.h\"\n\
             #include \"target.h\"\n"
                .to_string(),
        ),
    };
    let undefine = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once("p03-registry-undef", "#include \"target-registry.h\"\n"),
        operation: Operation::InsertAfter(
            include_str!("../../templates/gcc/snippets/p03-registry-undef.cc").to_string(),
        ),
    };
    let initialize_field = Edit::Anchored {
        file: "gcc/target-registry.cc".into(),
        anchor: Anchor::once("p03-registry-init", "  &targetm\n};\n"),
        operation: Operation::Replace("  &targetm,\n  insn_data\n};\n".to_string()),
    };

    let transform = Transform {
        edits: vec![
            forward_declare,
            add_field,
            include_backend,
            route_core_uses,
            add_includes,
            undefine,
            initialize_field,
        ],
        log: vec![
            LogEntry::new(
                "gcc/target-backend.h",
                Some("insn_data_d"),
                "Forward-declare.",
            ),
            LogEntry::new(
                "gcc/target-backend.h",
                Some("target_backend"),
                "Add the insn_data field.",
            ),
            LogEntry::new("gcc/recog.h", None, "Include target-backend.h."),
            LogEntry::new(
                "gcc/recog.h",
                Some("insn_data"),
                "In multi-target builds, route core references through \
                 this_target_backend.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                None,
                "Include backend.h, rtl.h, insn-config.h and recog.h.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("insn_data"),
                "Undefine: the registry captures the underlying table.",
            ),
            LogEntry::new(
                "gcc/target-registry.cc",
                Some("default_target_backend"),
                "Initialize the insn_data field.",
            ),
        ],
    };

    CommitPlan {
        slug: "p03-accessors/01-insn-data".into(),
        title: "Route core insn_data references through the backend descriptor".into(),
        body: vec![
            "In multi-target builds, core translation units see insn_data as \
             this_target_backend->insn_data, so every existing use addresses \
             the active target's generated table without any change at the \
             use sites. Target code (IN_TARGET_CODE, including the generated \
             insn-output.cc that defines the array) and the registry keep the \
             underlying symbol in scope. Single-target builds are unchanged: \
             the macro is only defined under ENABLE_MULTI_TARGET."
                .to_string(),
        ],
        transforms: vec![transform],
    }
}
