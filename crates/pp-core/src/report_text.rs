//! The texts of `ReportText.resx` (neutral language, English) that the reports use. The C# reads them from
//! localized resources; the translations are not ported in this phase. `{0}`, `{1}` and so on are the
//! placeholders of `string.Format`.

#![allow(non_snake_case)]

/// `ColumnHeader_Climb`.
pub fn COLUMN_HEADER_CLIMB() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Climb", "Climb")
}
/// `ColumnHeader_Code`.
pub fn COLUMN_HEADER_CODE() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Code", "Code")
}
/// `ColumnHeader_Column`.
pub fn COLUMN_HEADER_COLUMN() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Column", "Column")
}
/// `ColumnHeader_Control`.
pub fn COLUMN_HEADER_CONTROL() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Control", "Control")
}
/// `ColumnHeader_ControlCodes`.
pub fn COLUMN_HEADER_CONTROL_CODES() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_ControlCodes", "Control codes")
}
/// `ColumnHeader_Controls`.
pub fn COLUMN_HEADER_CONTROLS() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Controls", "Controls")
}
/// `ColumnHeader_Course`.
pub fn COLUMN_HEADER_COURSE() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Course", "Course")
}
/// `ColumnHeader_Courses`.
pub fn COLUMN_HEADER_COURSES() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Courses", "Courses")
}
/// `ColumnHeader_Distance`.
pub fn COLUMN_HEADER_DISTANCE() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Distance", "Distance")
}
/// `ColumnHeader_Item`.
pub fn COLUMN_HEADER_ITEM() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Item", "Item")
}
/// `ColumnHeader_Leg`.
pub fn COLUMN_HEADER_LEG() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Leg", "Leg")
}
/// `ColumnHeader_Length`.
pub fn COLUMN_HEADER_LENGTH() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Length", "Length")
}
/// `ColumnHeader_Load`.
pub fn COLUMN_HEADER_LOAD() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Load", "Load")
}
/// `ColumnHeader_Location`.
pub fn COLUMN_HEADER_LOCATION() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Location", "Location")
}
/// `ColumnHeader_NumberOfCourses`.
pub fn COLUMN_HEADER_NUMBER_OF_COURSES() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_NumberOfCourses", "# Courses")
}
/// `ColumnHeader_Reason`.
pub fn COLUMN_HEADER_REASON() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Reason", "Reason")
}
/// `ColumnHeader_SameSymbol`.
pub fn COLUMN_HEADER_SAME_SYMBOL() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_SameSymbol", "Same symbol?")
}
/// `ColumnHeader_Visits`.
pub fn COLUMN_HEADER_VISITS() -> &'static str {
    crate::textos::com_recuo("ReportText", "ColumnHeader_Visits", "Visits")
}
/// `CourseSummary_Title`.
pub fn COURSE_SUMMARY_TITLE() -> &'static str {
    crate::textos::com_recuo("ReportText", "CourseSummary_Title", "Course Summary for {0}")
}
/// `CrossRef_Title`.
pub fn CROSS_REF_TITLE() -> &'static str {
    crate::textos::com_recuo("ReportText", "CrossRef_Title", "Control cross-reference for {0}")
}
/// `EventAudit_BothDirectionsLegs`.
pub fn EVENT_AUDIT_BOTH_DIRECTIONS_LEGS() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_BothDirectionsLegs", "Legs Run in Both Directions")
}
/// `EventAudit_CloseTogetherControls`.
pub fn EVENT_AUDIT_CLOSE_TOGETHER_CONTROLS() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_CloseTogetherControls", "Close Together Controls")
}
/// `EventAudit_CloseTogetherExplanation`.
pub fn EVENT_AUDIT_CLOSE_TOGETHER_EXPLANATION() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "EventAudit_CloseTogetherExplanation",
        "The following table shows all control pairs that are within {0} meters of each other. The same symbol column shows whether the two controls have the same primary symbol (column D).",
    )
}
/// `EventAudit_MissingBoxes`.
pub fn EVENT_AUDIT_MISSING_BOXES() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingBoxes", "Missing Description Boxes")
}
/// `EventAudit_MissingClimb`.
pub fn EVENT_AUDIT_MISSING_CLIMB() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "EventAudit_MissingClimb",
        "Regular courses should indicate the amount of climb",
    )
}
/// `EventAudit_MissingD`.
pub fn EVENT_AUDIT_MISSING_D() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingD", "All controls must have a main feature in column D")
}
/// `EventAudit_MissingEBetween`.
pub fn EVENT_AUDIT_MISSING_EBETWEEN() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "EventAudit_MissingEBetween",
        "When \"between\" is in column G, two features must be shown in columns D and E",
    )
}
/// `EventAudit_MissingEJunction`.
pub fn EVENT_AUDIT_MISSING_EJUNCTION() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "EventAudit_MissingEJunction",
        "When \"junction\" or \"crossing\" is in column F, two features must be shown in columns D and E",
    )
}
/// `EventAudit_MissingFinish`.
pub fn EVENT_AUDIT_MISSING_FINISH() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingFinish", "Regular courses should have a finish circle")
}
/// `EventAudit_MissingItems`.
pub fn EVENT_AUDIT_MISSING_ITEMS() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingItems", "Missing Items in Courses")
}
/// `EventAudit_MissingLoad`.
pub fn EVENT_AUDIT_MISSING_LOAD() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingLoad", "Course should have expected competitor load")
}
/// `EventAudit_MissingPunch`.
pub fn EVENT_AUDIT_MISSING_PUNCH() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingPunch", "No punch pattern defined")
}
/// `EventAudit_MissingPunchPatterns`.
pub fn EVENT_AUDIT_MISSING_PUNCH_PATTERNS() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingPunchPatterns", "Missing Punch Patterns")
}
/// `EventAudit_MissingScore`.
pub fn EVENT_AUDIT_MISSING_SCORE() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "EventAudit_MissingScore",
        "Score course should have score set for all controls or no controls",
    )
}
/// `EventAudit_MissingScores`.
pub fn EVENT_AUDIT_MISSING_SCORES() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingScores", "Missing Scores")
}
/// `EventAudit_MissingStart`.
pub fn EVENT_AUDIT_MISSING_START() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingStart", "Regular courses should have a start triangle")
}
/// `EventAudit_MissingStartScore`.
pub fn EVENT_AUDIT_MISSING_START_SCORE() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_MissingStartScore", "Score courses should have a start triangle")
}
/// `EventAudit_No`.
pub fn EVENT_AUDIT_NO() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_No", "No")
}
/// `EventAudit_NoProblems`.
pub fn EVENT_AUDIT_NO_PROBLEMS() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_NoProblems", "No problems found.")
}
/// `EventAudit_RepeatControl`.
pub fn EVENT_AUDIT_REPEAT_CONTROL() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "EventAudit_RepeatControl",
        "Course \"{0}\" contains control \"{1}\" twice in a row.",
    )
}
/// `EventAudit_RepeatedControls`.
pub fn EVENT_AUDIT_REPEATED_CONTROLS() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_RepeatedControls", "Repeated Controls")
}
/// `EventAudit_ScoreDuplicateControl`.
pub fn EVENT_AUDIT_SCORE_DUPLICATE_CONTROL() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "EventAudit_ScoreDuplicateControl",
        "Score course \"{0}\" contains control \"{1}\" twice. ",
    )
}
/// `EventAudit_Title`.
pub fn EVENT_AUDIT_TITLE() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_Title", "Event Audit for {0}")
}
/// `EventAudit_UnusedControls`.
pub fn EVENT_AUDIT_UNUSED_CONTROLS() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_UnusedControls", "Unused Controls")
}
/// `EventAudit_UnusedControlsExplanation`.
pub fn EVENT_AUDIT_UNUSED_CONTROLS_EXPLANATION() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "EventAudit_UnusedControlsExplanation",
        "The following controls are present in the All Controls collection but are not used in any course. To remove them, use the \"Remove Unused Controls\" command on the \"Event\" menu. These controls will not be considered further in this report.",
    )
}
/// `EventAudit_Yes`.
pub fn EVENT_AUDIT_YES() -> &'static str {
    crate::textos::com_recuo("ReportText", "EventAudit_Yes", "Yes")
}
/// `LegLength_Average`.
pub fn LEG_LENGTH_AVERAGE() -> &'static str {
    crate::textos::com_recuo("ReportText", "LegLength_Average", "Average")
}
/// `LegLength_CourseInfo`.
pub fn LEG_LENGTH_COURSE_INFO() -> &'static str {
    crate::textos::com_recuo("ReportText", "LegLength_CourseInfo", "{0} ({1} controls, {2}, {3} m climb)")
}
/// `LegLength_CourseInfoNoClimb`.
pub fn LEG_LENGTH_COURSE_INFO_NO_CLIMB() -> &'static str {
    crate::textos::com_recuo("ReportText", "LegLength_CourseInfoNoClimb", "{0} ({1} controls, {2})")
}
/// `LegLength_Title`.
pub fn LEG_LENGTH_TITLE() -> &'static str {
    crate::textos::com_recuo("ReportText", "LegLength_Title", "Leg Length Report for {0}")
}
/// `Load_ButterflyExists`.
pub fn LOAD_BUTTERFLY_EXISTS() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "Load_ButterflyExists",
        "Some controls are visited multiple times on the same course. The second load number counts each visit to a control separately.",
    )
}
/// `Load_ControlLoadSection`.
pub fn LOAD_CONTROL_LOAD_SECTION() -> &'static str {
    crate::textos::com_recuo("ReportText", "Load_ControlLoadSection", "Control load")
}
/// `Load_LegLoadSection`.
pub fn LOAD_LEG_LOAD_SECTION() -> &'static str {
    crate::textos::com_recuo("ReportText", "Load_LegLoadSection", "Leg load")
}
/// `Load_MissingLoads`.
pub fn LOAD_MISSING_LOADS() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "Load_MissingLoads",
        "Some or all courses do not have competitor loads set for them. The loads listed below may be incorrect or missing for this reason. To set competitor loads, select \"Competitor Load\" from the \"Course\" menu.",
    )
}
/// `Load_OnlyLegsMoreThanOnce`.
pub fn LOAD_ONLY_LEGS_MORE_THAN_ONCE() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "Load_OnlyLegsMoreThanOnce",
        "(only legs used by more than one course appear in the following table)",
    )
}
/// `Load_Title`.
pub fn LOAD_TITLE() -> &'static str {
    crate::textos::com_recuo("ReportText", "Load_Title", "Competitor Load Summary for {0}")
}
/// `Load_VariationsExist`.
pub fn LOAD_VARIATIONS_EXIST() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "Load_VariationsExist",
        "One or more courses has variations. Load numbers will be computed assuming that competitors are evenly distributed between forks.",
    )
}
/// `Load_Warning`.
pub fn LOAD_WARNING() -> &'static str {
    crate::textos::com_recuo("ReportText", "Load_Warning", "WARNING:")
}
/// `Note`.
pub fn NOTE() -> &'static str {
    crate::textos::com_recuo("ReportText", "Note", "NOTE: ")
}
/// `RelayVariation_BranchWarning`.
pub fn RELAY_VARIATION_BRANCH_WARNING() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "RelayVariation_BranchWarning",
        "Warning: due to the number of legs specified, the fork at control {0} will not be used evenly. {1} leg(s) will use branch(es) {2}, while {3} leg(s) will use branch(es) {4}. ",
    )
}
/// `RelayVariation_LegHeader`.
pub fn RELAY_VARIATION_LEG_HEADER() -> &'static str {
    crate::textos::com_recuo("ReportText", "RelayVariation_LegHeader", "Leg {0}")
}
/// `RelayVariation_NoTeams`.
pub fn RELAY_VARIATION_NO_TEAMS() -> &'static str {
    crate::textos::com_recuo(
        "ReportText",
        "RelayVariation_NoTeams",
        "No relay teams have been defined yet. Selected the desired number of teams and legs and press the \"Assign Variations\" button.",
    )
}
/// `RelayVariation_TeamNumber`.
pub fn RELAY_VARIATION_TEAM_NUMBER() -> &'static str {
    crate::textos::com_recuo("ReportText", "RelayVariation_TeamNumber", "Team {0}")
}
/// `RelayVariation_Title`.
pub fn RELAY_VARIATION_TITLE() -> &'static str {
    crate::textos::com_recuo("ReportText", "RelayVariation_Title", "Relay Assignments for {0}")
}
