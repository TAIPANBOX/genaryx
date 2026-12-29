Feature: A run on the Money panel opens into its cost by component

  The split comes from the gateway's own command, `tokenfuse run-cost --json`,
  read over the call trace on this box. The console draws what the gateway gave
  and nothing else (invariant 59).

  # @test:a_run_reads_as_its_components_in_decimal_text
  # @test:each_component_the_gateway_gave_is_drawn_with_its_money
  Scenario: The components of a run are shown as money
    Given a trace that holds a run's calls
    When an operator opens that run's cost
    Then each component the gateway gave is shown with its decimal dollars

  # @test:an_estimate_is_never_shown_without_the_word_estimate
  Scenario: An estimate is labelled and never added to the total
    Given a run whose tool results were estimated
    When the cost is shown
    Then every estimated figure says it is an estimate
    And the total is the gateway's cost alone

  # @test:a_component_the_gateway_did_not_give_is_not_in_the_answer
  # @test:a_component_the_gateway_did_not_give_is_never_drawn
  Scenario: A component the gateway did not give is not drawn
    Given an answer without one of the components
    When the cost is shown
    Then no line is drawn for it

  # @test:run_cost_is_run_only_after_the_version_says_it_has_it
  Scenario: An older gateway is never asked for a command it lacks
    Given a gateway older than the one that added run-cost
    When an operator opens a run's cost
    Then the gateway is asked for its version only
    And the panel says this gateway version has no such command

  # @test:a_newer_gateway_is_asked_with_the_run_id_as_an_argument_of_its_own
  Scenario: A run id is an argument and never a shell line
    Given a run id that looks like a flag or a shell command
    When the console asks the gateway about it
    Then the id reaches the gateway as one argument and nothing else runs

  # @test:a_hung_child_is_killed_at_its_time_limit
  Scenario: A gateway that does not answer is stopped
    Given a gateway that never finishes
    When the console asks it about a run
    Then it is killed at its time limit with everything it started

  # @test:calls_priced_from_a_row_the_price_book_lacks_are_shown
  Scenario: A split weighed at fallback rates says so
    Given calls priced from a row this price book does not have
    When the cost is shown
    Then their number is on the panel with the setting that fixes it

  # @test:an_answer_whose_figures_do_not_add_up_or_name_another_run_is_refused
  Scenario: Figures that disagree are not shown
    Given an answer whose components do not add up to its cost
    When the console reads it
    Then no figure from it is shown
