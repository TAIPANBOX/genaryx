Feature: A tool run has an end
  Anyone who may view the console may ask for a scan, and the target is theirs to
  type. A run that never ends must not stay on the server.

  # @test:a_qryx_that_does_not_finish_is_stopped_and_gives_no_verdict
  # @test:a_qryx_that_leaves_its_output_open_is_not_waited_for
  # @test:a_proof_tool_that_leaves_its_output_open_is_not_waited_for
  Scenario: Qryx does not finish
    Given a target that Qryx cannot get to the end of
    When the time limit passes
    Then the Qryx process is stopped
    And the operator reads that it did not finish, never a report or a verdict

  # @test:a_qryx_run_past_the_number_allowed_is_refused_and_starts_nothing
  # @test:every_qryx_client_has_the_limit_and_counts_in_one_set
  # @test:a_process_that_outlives_its_stop_keeps_its_place
  # @test:a_pack_counts_its_qryx_runs_apart_from_the_scans
  Scenario: Too many runs at once
    Given as many Qryx runs as the console allows
    When one more is asked for
    Then it is refused at once, and says to try again

  # @test:a_long_qryx_answer_arrives_whole
  Scenario: A long report
    Given a report longer than a pipe holds
    When Qryx finishes in time
    Then the whole report arrives

  # @test:a_qryx_answer_with_no_measure_is_refused
  Scenario: A report too large to hold
    Given a report larger than the console reads
    When Qryx prints it
    Then it is refused, never cut short and shown

  # @test:a_tool_that_does_not_finish_is_stopped_whoever_runs_it
  Scenario: Another tool does not finish
    Given a cost report or a drill whose tool never ends
    When its time limit passes
    Then that tool is stopped too
    And the operator reads which tool did not finish

  # @test:an_idryx_that_does_not_finish_is_named_as_such
  # @test:a_cloud_cli_that_does_not_finish_is_named_as_such
  # @test:a_verdryx_run_past_the_number_allowed_is_refused_by_name
  Scenario: The operator reads which tool it was
    Given an identity scan, a cloud listing or an eval
    When it does not finish or finds no free place
    Then the answer names that tool and says why

  # @test:a_stopped_tool_takes_what_it_started_with_it
  Scenario: The tool is a script around another program
    Given a cloud CLI that starts a second program to do the work
    When its time limit passes
    Then the second program is stopped with it

  # @test:a_pack_counts_its_export_apart_from_the_copilots_reads
  # @test:the_reachability_check_counts_apart_from_the_other_ssh_runs
  Scenario: Viewers cannot take an admin's places
    Given viewers use every place a viewer's request may take
    When an admin builds an evidence pack or reads a file on the box
    Then it starts all the same
