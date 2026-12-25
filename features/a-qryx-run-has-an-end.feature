Feature: A Qryx run has an end
  Anyone who may view the console may ask for a scan, and the target is theirs to
  type. A run that never ends must not stay on the server.

  # @test:a_qryx_that_does_not_finish_is_stopped_and_gives_no_verdict
  # @test:a_qryx_that_leaves_its_output_open_is_not_waited_for
  Scenario: Qryx does not finish
    Given a target that Qryx cannot get to the end of
    When the time limit passes
    Then the Qryx process is stopped
    And the operator reads that it did not finish, never a report or a verdict

  # @test:a_qryx_run_past_the_limit_is_refused_and_a_gone_caller_frees_nothing
  Scenario: Too many runs at once
    Given as many Qryx runs as the console allows
    When one more is asked for
    Then it is refused at once, and says to try again

  # @test:a_long_qryx_answer_arrives_whole
  Scenario: A long report
    Given a report longer than a pipe holds
    When Qryx finishes in time
    Then the whole report arrives
