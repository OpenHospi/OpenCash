// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

use laravel::db::{self, Transaction};

// The schema builder has no row-level security.
const RULES: &str = "
ALTER TABLE congressus_role_mappings ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON congressus_role_mappings USING (vereniging_id = current_vereniging());
ALTER TABLE congressus_role_proposals ENABLE ROW LEVEL SECURITY, FORCE ROW LEVEL SECURITY;
CREATE POLICY vereniging ON congressus_role_proposals USING (vereniging_id = current_vereniging());
";

// A Congressus group or group folder whose memberships propose roles, and the roles they proposed
// (docs/ARCHITECTURE.md 4.4, "Rollen uit Congressus-groepen"; #56). A proposal grants nothing: a
// person confirms or dismisses it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("congressus_role_mappings", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            // The API id of a group, or of a folder whose current groups count, sub-folders included.
            table.big_integer("group_id").nullable();
            table.big_integer("folder_id").nullable();
            table.text("kind");
            // The group's or folder's name when it was mapped, encrypted as record
            // `congressus_role_mappings/<id>/label`.
            table.binary("label");
            // For a bestuur mapping, the membership functions that propose the penningmeester, a
            // JSON array encrypted as record `congressus_role_mappings/<id>/penningmeester_functions`.
            table.binary("penningmeester_functions").nullable();
            table.foreign_id("mapped_by");
            table.timestamp_tz("mapped_at").use_current();
            table.unique(["vereniging_id", "id"]);
            table.unique(["vereniging_id", "group_id"]);
            table.unique(["vereniging_id", "folder_id"]);
            table
                .foreign(["vereniging_id", "mapped_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "congressus_role_mappings_source_check",
                db::raw!("(group_id IS NULL) <> (folder_id IS NULL)"),
            );
            table.check(
                "congressus_role_mappings_kind_check",
                db::raw!("kind IN ('bestuur', 'kascommissie')"),
            );
            table.check(
                "congressus_role_mappings_label_check",
                db::raw!("length(label) >= 29 AND get_byte(label, 0) = 1"),
            );
            table.check(
                "congressus_role_mappings_function_check",
                db::raw!("penningmeester_functions IS NULL OR (kind = 'bestuur' AND length(penningmeester_functions) >= 29 AND get_byte(penningmeester_functions, 0) = 1)"),
            );
        })
        .await?;
    tx.schema()
        .create("congressus_role_proposals", |table| {
            table.id();
            table
                .foreign_id("vereniging_id")
                .default(db::raw!("current_vereniging()"))
                .references("verenigingen");
            table.foreign_id("mapping_id");
            // The Congressus group membership and member behind the proposal.
            table.big_integer("membership_id");
            table.big_integer("member_id");
            table.text("kind");
            // The start of the membership's group, or else of the membership, which a kascommissie
            // role takes as the ALV date unless changed.
            table.date("starts_on").nullable();
            // The member's name, encrypted as record `congressus_role_proposals/<id>/name`.
            table.binary("name");
            // The user the member is, by the Congressus member id or, as a proposal only, by the
            // e-mail address.
            table.foreign_id("user_id").nullable();
            table.boolean("by_email").default(false);
            table.text("outcome").nullable();
            table.foreign_id("decided_by").nullable();
            table.timestamp_tz("decided_at").nullable();
            table.timestamp_tz("proposed_at").use_current();
            // For a confirmed proposal, the day OpenCash found the membership behind it ended.
            table.date("ended_on").nullable();
            table.unique(["vereniging_id", "membership_id", "kind"]);
            table
                .foreign(["vereniging_id", "mapping_id"])
                .references("congressus_role_mappings", ["vereniging_id", "id"])
                .cascade_on_delete();
            table
                .foreign(["vereniging_id", "user_id"])
                .references("users", ["vereniging_id", "id"]);
            table
                .foreign(["vereniging_id", "decided_by"])
                .references("users", ["vereniging_id", "id"]);
            table.check(
                "congressus_role_proposals_kind_check",
                db::raw!("kind IN ('penningmeester', 'bestuur', 'kascommissie')"),
            );
            table.check(
                "congressus_role_proposals_name_check",
                db::raw!("length(name) >= 29 AND get_byte(name, 0) = 1"),
            );
            table.check(
                "congressus_role_proposals_decision_check",
                db::raw!("(outcome IS NULL AND decided_by IS NULL AND decided_at IS NULL) OR (outcome IN ('confirmed', 'dismissed') AND decided_by IS NOT NULL AND decided_at IS NOT NULL)"),
            );
            table.check(
                "congressus_role_proposals_ended_check",
                db::raw!("ended_on IS NULL OR outcome = 'confirmed'"),
            );
            table.check(
                "congressus_role_proposals_match_check",
                db::raw!("NOT by_email OR user_id IS NOT NULL"),
            );
        })
        .await?;
    tx.query(RULES).unprepared().await?;

    Ok(())
}
