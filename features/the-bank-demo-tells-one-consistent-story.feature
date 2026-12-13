Feature: The bank demo scenario tells one consistent story

  The preview can run a second demo world, a bank, selected with
  `VITE_GENARYX_SCENARIO=meridian-bank` (`pnpm dev:mock:bank`). Its figures
  come from one scenario file (`apps/web/src/demo/meridian-bank.scenario.json`);
  everything the file does not list is derived from it, so a figure reads the
  same in every tab. Without the variable the preview and the public demo
  build are the four-unit world they always were.

  @decided 2026-12-13: an agent's spend in any tab is its scenario figure, a
  unit's spend is the sum of its agents, and the people are the scenario's.
  The governance story is behaviour as well as money: every behaviour
  incident in the file is an incident, a bus event and an agent-card fact.

  # @test:the_fleet_is_the_scenario_fleet
  Scenario: The fleet is the scenario's fleet
    Given the preview runs the bank scenario
    When the console lists the agents
    Then it lists exactly the scenario's agents

  # @test:every_agent_spends_its_scenario_figure_across_its_runs
  Scenario: An agent's runs add up to its scenario spend
    Given the preview runs the bank scenario
    When the console lists the runs of any agent
    Then their spend and calls add up to that agent's month-to-date figures

  # @test:unit_totals_reconcile_with_the_scenario_and_the_runs
  Scenario: Unit totals reconcile everywhere
    Given the preview runs the bank scenario
    When the console reads unit caps, the overview and the owners
    Then each unit's spend is the sum of its agents and its cap is its budget

  # @test:the_hero_card_tells_the_story
  Scenario: The loan-document reviewer's card tells its story
    Given the preview runs the bank scenario
    When an operator opens the loan-document reviewer
    Then it names its owner, unit, cost centre, budget, job description, lifecycle and delegation

  # @test:every_behaviour_incident_and_both_anomalies_are_incidents_and_on_the_bus
  Scenario: Behaviour incidents are incidents and bus events
    Given the preview runs the bank scenario
    When the console reads incidents and the bus
    Then every behaviour incident and both spend anomalies are there, with the steps of the injection case

  # @test:felyx_answers_from_its_sessions_and_reads_the_injection_case
  Scenario: Felyx shows its sessions and reads the injection case
    Given the preview runs the bank scenario
    When an operator opens Copilot or asks Felyx to explain the injection incident
    Then the sessions, proposals and outcomes are listed and the reading names the document

  # @test:no_tab_command_answers_empty
  Scenario: No tab answers empty
    Given the preview runs the bank scenario
    When each tab's reads are answered
    Then none of them is empty

  # @test:the_default_fleet_is_the_four_unit_estate
  Scenario: Without the variable the preview is unchanged
    Given the preview runs without a scenario
    When the console lists the agents
    Then it is the four-unit world and the bank-only reads answer nothing

  # @test:the_finops_sections_show_chargeback_unit_economics_routines_models_and_caching
  Scenario: Money shows the FinOps work of the month
    Given the preview runs the bank scenario
    When an operator opens Money
    Then chargeback and showback, unit economics, the routines agents run, spend by model and team, and caching are shown

  # @test:the_behaviour_section_lists_every_behaviour_incident_with_what_caught_it
  Scenario: Incidents explain behaviour governance
    Given the preview runs the bank scenario
    When an operator opens Incidents
    Then every behaviour incident is listed with what caught it and what happened

  # @test:the_logging_section_lists_the_pipeline
  Scenario: Record and Evidence show how every call is recorded
    Given the preview runs the bank scenario
    When an operator opens Record or Evidence
    Then the logging pipeline is listed

  # @test:felyx_sessions_show_question_proposal_and_signed_outcome
  Scenario: Copilot shows Felyx's sessions
    Given the preview runs the bank scenario
    When an operator opens Copilot
    Then each session shows its question, answer, proposal and signed outcome

  # @test:the_agent_profile_shows_owner_job_description_tokens_incidents_and_lifecycle
  Scenario: An agent's profile shows its owner, job description, tokens and lifecycle
    Given the preview runs the bank scenario
    When an operator opens an agent card or Agent 360
    Then the owner, cost centre, budget, held and denied actions, token split, incidents and lifecycle are shown

  # @test:nothing_renders_where_the_preview_does_not_answer
  Scenario: The bank panels stay away from every other build
    Given the preview runs without the bank scenario, or a real box answers
    When a bank panel asks for its read
    Then it renders nothing

  # @test:no_agent_is_stopped_before_its_policy_began_to_decide
  Scenario: Nothing is refused before an agent's policy begins to decide
    Given the preview runs the bank scenario
    When an operator reads the stops of any agent
    Then none is earlier than that agent's enforce event, an agent still in its shadow week has none, and the INC-2291 hold stays on 9 December

  # @test:bank_presets_use_the_newest_models_through_the_stack_gateway
  Scenario: Felyx's cloud presets go through the stack's gateway
    Given the preview runs the bank scenario
    When an operator opens Connect Felyx
    Then the cloud presets are the newest models and their base URL is the stack's TokenFuse gateway

  # @test:outside_the_bank_scenario_the_product_presets_are_unchanged
  Scenario: The product presets stay as they are outside the bank scenario
    Given the preview runs without the bank scenario
    When an operator opens Connect Felyx
    Then the presets are the product's own
