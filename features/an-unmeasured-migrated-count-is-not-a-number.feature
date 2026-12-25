Feature: An unmeasured migrated count is not a number
  Qryx can count what was migrated only against an earlier snapshot. Without one
  it says "not measured", and the console says the same.

  # @test:the_ncsc_report_of_the_bundled_qryx_reads_and_keeps_an_unmeasured_count_null
  # @test:an_unmeasured_migrated_count_is_never_shown_as_a_number
  Scenario: No earlier snapshot to compare with
    Given a Qryx report that did not measure the migrated count
    When the operator opens the PQC timeline
    Then the report opens
    And "migrated" reads "not measured", with Qryx's reason

  # @test:a_measured_migrated_count_is_shown
  Scenario: Qryx measured the count
    Given a Qryx report with a measured migrated count
    When the operator opens the PQC timeline
    Then "migrated" shows that number
