Feature: The address of an approval opens its row and decides nothing

  When a tool call is held, TokenFuse can send the person an address of this
  console. The person who follows it should land on that approval and not on the
  first screen, and learn at once if somebody has already dealt with it.

  @decided 2026-12-30: the address is a place to look at, never a decision.

  # @test:the_address_tokenfuse_gives_names_one_approval
  # @test:the_address_opens_policy_with_that_row_marked_and_in_view
  # @test:following_an_address_decides_nothing_and_sends_no_id
  Scenario: An approver follows the address of a waiting approval
    Given a held call whose approval waits
    When an approver opens its address
    Then the Policy tab is open with that row marked and in view
    And nothing was granted or denied

  # @test:the_address_outlives_the_sign_in_and_leads_to_no_other_host
  Scenario: The person is not signed in
    Given nobody is signed in to the console
    When a person opens the address and signs in
    Then the approval is in front of them
    And the console led to no other host

  # @test:a_closed_approval_says_how_it_was_closed
  # @test:an_approval_already_closed_says_so_and_marks_its_history_row
  Scenario: The approval is closed already
    Given an approval that was decided, withdrawn or left to expire
    When a person opens its address
    Then the page says that it no longer waits, and which of these happened

  # @test:an_unknown_approval_is_said_to_be_unknown_and_nothing_is_guessed
  # @test:a_list_that_was_not_read_says_nothing_about_the_approval
  Scenario: The policy plane lists no such approval
    Given an id the policy plane does not list
    When a person opens its address
    Then the page says that it is not listed and gives no reason of its own

  # @test:a_viewer_is_told_that_the_role_cannot_decide
  # @test:an_unknown_approval_and_a_viewer_are_told_apart
  Scenario: A viewer follows the address
    Given a person signed in as a viewer
    When they open the address of a waiting approval
    Then the page says that a viewer cannot decide it

  # @test:an_id_of_another_shape_is_never_carried_on
  # @test:an_address_with_a_hostile_id_opens_policy_and_draws_none_of_it
  Scenario: The id in the address is not an id
    Given an address whose id carries markup
    When a person opens it
    Then the page says that the address names no approval
    And the text of the id is neither drawn nor sent
