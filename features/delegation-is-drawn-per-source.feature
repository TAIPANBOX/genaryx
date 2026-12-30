Feature: Who an agent acts for is drawn one chain per source

  Several sources can say who an agent acts for: an inventory, a bus stream, a
  file nothing declares. Since idryx 1.5.0 the console receives every one of
  their chains. An arrow between two principals is a claim that somebody
  reported that order, so the console draws it only inside one source's chain.

  # @test:each_source_draws_its_own_delegation_chain
  # @test:identity_keeps_each_delegation_chain_with_its_source
  Scenario: Two sources name different principals
    Given the agent inventory says the planner acts for role:deploy
    And the tokenfuse stream says it acts for ann through the lead agent
    When the operator reads the planner's row in the identities table or its export
    Then there is one chain named by agents and one named by tokenfuse
    And no arrow joins role:deploy to ann

  # @test:a_source_whose_order_was_lost_is_marked_and_draws_no_arrow
  Scenario: The order of a chain was not kept
    Given idryx kept the principals of a tokenfuse chain and not their order
    When the operator reads the row
    Then those principals are listed with commas and marked "order not kept"

  # @test:an_idryx_without_chains_lists_principals_and_draws_no_arrow
  # @test:identity_from_an_idryx_before_1_5_has_principals_and_no_chains
  Scenario: The box runs an idryx older than 1.5.0
    Given idryx sends principals and no chains
    When the operator reads the row
    Then the principals are listed with commas and no arrow

  # @test:a_principal_cannot_draw_an_arrow_or_a_source_of_its_own
  # @test:a_chains_principals_are_ids_and_its_source_text_is_fenced
  Scenario: A principal's name is written to read as a chain
    Given a producer names a principal that holds an arrow and a source in brackets
    When the console draws it or hands it to Felyx
    Then the whole name is one quoted principal, and Felyx receives it as data

  # @test:a_long_delegation_is_cut_on_screen_and_whole_in_the_export
  # @test:a_long_list_of_principals_is_cut_and_says_how_long_it_was
  Scenario: An agent acts for a thousand users
    Given one agent acts for a thousand users
    When the operator reads its row, its case file and its export
    Then the row and the case file say how many they left out
    And the export holds all of them

  # @test:an_identity_a_source_calls_an_agent_is_counted_and_labelled_as_one
  # @test:a_source_is_drawn_in_the_form_idryx_made_safe
  Scenario: An IAM user acts as an agent
    Given an inventory lists a user and a bus stream calls the same identity an agent
    When the operator opens the identities table and the access matrix
    Then the user is labelled human and agent, and has a row in the matrix
