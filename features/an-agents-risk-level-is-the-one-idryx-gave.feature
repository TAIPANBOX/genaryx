Feature: An agent's risk level is the one idryx gave

  idryx gives each agent one level and names what it stands on. The console
  draws that level and computes none. What it must never do is let a missing
  level, an unknown one or an old one look like an agent with nothing against
  it.

  @decided 2026-12-29: one level per agent, given by idryx; the console shows it
  with its reasons and with what was not read.

  # @test:risk_is_carried_as_idryx_gave_it
  # @test:each_level_is_drawn_as_idryx_gave_it
  # @test:a_critical_level_lists_its_findings_and_the_rule_that_raised_it
  Scenario: An agent has a critical level
    Given idryx gives an agent critical, for two high findings of different kinds
    When the operator opens the agent
    Then the level is critical
    And both findings are listed with the rule that raised the level

  # @test:an_agent_with_no_row_is_not_reported_never_baseline
  # @test:unknown_and_a_missing_level_look_like_neither_baseline_nor_green
  Scenario: idryx gives an agent no level
    Given the document idryx serves has no row for an agent
    When the operator reads the identities table
    Then the agent's level is "not reported" in an empty frame
    And it is not baseline

  # @test:a_level_this_console_does_not_know_never_reads_as_an_all_clear
  # @test:a_level_this_console_does_not_know_reaches_the_page_as_itself
  Scenario: A newer idryx sends a level this console does not know
    Given idryx gives an agent the level "severe"
    When the operator sorts the table by risk
    Then the agent stands first, as an unrecognised level to be read as unknown

  # @test:an_idryx_older_than_the_level_is_told_from_a_failure
  # @test:a_box_whose_idryx_reports_no_level_shows_not_reported_never_baseline
  # @test:the_table_against_an_older_idryx_keeps_every_row_and_names_the_version
  Scenario: The box runs an idryx older than 1.6.0
    Given idryx answers 404 for the levels
    When the operator opens the identities table
    Then every identity is there
    And the table says that a level needs idryx 1.6.0 or later

  # @test:an_unreachable_or_unreadable_idryx_is_an_error_and_not_no_risk
  # @test:an_unreachable_idryx_is_an_error_and_not_no_risk
  Scenario: idryx does not answer
    Given idryx cannot be reached
    When the operator opens the identities table
    Then each agent's level is "not read" and the failure is shown

  # @test:a_lower_bound_says_so_and_names_what_did_not_see_the_agent
  # @test:a_plane_not_read_says_why_and_which_detectors_could_not_answer
  Scenario: Part of what a level needs was not read
    Given idryx gives an agent high as a lower bound
    When the operator opens the agent
    Then the level reads "high or above"
    And the planes that were not read or did not see the agent are named

  # @test:the_age_of_the_document_is_told_and_an_old_one_is_stale
  # @test:a_stale_baseline_says_so_on_its_badge
  # @test:a_stale_document_is_said_to_be_stale
  Scenario: The levels were computed long ago
    Given the levels were computed two hours ago
    When the operator reads a baseline agent
    Then its badge says "baseline, stale" in an empty frame

  # @test:hostile_text_is_drawn_as_text_and_cut
  # @test:a_level_in_a_saved_file_cannot_start_a_formula_or_a_line
  Scenario: An agent's name or a detector's name carries markup or a formula
    Given a producer chose text that is markup or starts a formula
    When it is drawn, or saved in the export
    Then it is text and nothing else

  # @test:an_export_carries_the_level_with_what_it_stands_on
  # @test:an_export_never_writes_a_level_that_was_not_read
  Scenario: The identities are saved to a file
    Given one agent with a level and one without
    When the operator saves the table
    Then the first has its level with its reasons and gaps
    And the second has "not reported" in the level column

  # @test:a_person_among_the_subjects_with_no_level_goes_no_further
  # @test:a_person_a_server_and_a_claim_have_no_level_to_report
  Scenario: The document names a person among those with no level
    Given idryx lists a person among the subjects it gives no level
    When the console reads the document
    Then that list goes no further than the connector
