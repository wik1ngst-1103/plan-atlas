# TASK-009 report

Implemented 10 MCP tools (create_feature, update_spec, set_track, get_feature, list_features, write_doc, write_checklist, record_converge, get_constitution, update_constitution) in src/mcp.rs; get_feature/list_features/get_constitution are read-only. create_plan description documents feature_id; INSTRUCTIONS state the feature vs plain-plan threshold; search_plans description now says {plans, tasks, topics, features}. update_plan now passes old.feature to with_frontmatter (test update_plan_keeps_feature_key). Added schemars::JsonSchema derive to OptStep and Step (src/feature/model.rs). get_feature returns {feature, plan} (plan = store.get_plan(plan_id), null if none). list_features(project omitted) = all projects. get_constitution returns the Markdown string or null.

TDD: RED `cargo test --test mcp -- feature_flow update_plan_keeps_feature tools_list` -> 3 failed (tools list lacked new names; feature_flow_over_mcp failed at create_feature; update_plan dropped feature key). GREEN: `cargo test --test mcp` -> 17 passed. Full gates (fmt, clippy -D warnings, cargo test) pass; no ts-rs output changed.

Note: in feature_flow_over_mcp derived.current is "implement" (not "checklist") because the plan has a task, so tasks step is done and the open checklist is flagged on its own step; gate_open is false. Test asserts that.
Files: src/mcp.rs, src/feature/model.rs, tests/mcp.rs.
