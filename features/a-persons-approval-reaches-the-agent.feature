Feature: A person's approval in the console reaches the agent

  When an operator granted a held call, wardryx returned the approval token once
  and never again, and the console decoded it and handed the web only the parsed
  fields. The enforcement point takes the raw token in the header
  x-fuse-approval-token on a retry, so a grant in the console opened nothing: no
  person could ever present what the agent needed. A token signed through Keyryx
  did not even decode, because the decoder read the first of its three segments.

  @decided 2026-11-07: the console shows the raw token once after a grant, with a
  copy button, the header's name, the expiry countdown and a plain line saying
  what it allows. It is a live credential with one copy, so it lives in that one
  answer and in the memory of the component that shows it, and it reaches no log,
  no record bus, no audit trail, no Felyx, no store and no URL. The inbox shows
  the reason for a hold and the target of the tool, so that nobody decides blind,
  and says so where wardryx sends no arguments or the arguments were truncated.

  @decided 2026-12-29: the console hides the raw grant by default and shows it
  only when a person asks for it, because a wardryx that keeps the grant applies
  it when the agent repeats the same call. Where wardryx keeps none, everything
  above holds as before.

  # @test:a_grant_answers_with_the_raw_token_wardryx_minted
  # @test:a_grant_through_the_router_answers_the_raw_token_and_keeps_no_copy
  # @test:a_grant_in_the_console_shows_the_raw_token_once_with_its_header
  # @test:the_panel_shows_the_raw_token_the_header_and_the_countdown
  Scenario: A grant shows the raw token once, with the header it goes in
    Given a call held for a person by a wardryx that keeps no grant
    When the operator grants it in the console
    Then the console shows the raw token wardryx minted
    And it names the header x-fuse-approval-token
    And the expiry countdown runs beside it

  # @test:the_panel_says_the_token_allows_one_call_bound_to_it_and_cannot_be_shown_again
  # @test:every_plain_line_says_the_token_cannot_be_shown_again
  # @test:the_exception_to_one_call_is_named_where_the_operator_reads_it
  Scenario: A plain line says what the token allows
    Given a token granted for one call
    When the operator reads the panel
    Then it says the token allows one call, bound to that call, and cannot be shown again
    And it names the one setting that makes a token repeat

  # @test:a_token_granted_on_a_hold_with_no_call_says_it_binds_none
  # @test:a_token_granted_on_a_hold_with_no_call_does_not_claim_to_be_bound_to_one
  Scenario: A token granted on a hold that named no call does not claim to be bound to one
    Given a hold that named no single call, a model call for instance
    When the operator grants it
    Then the panel says what the token is bound to instead

  # @test:the_copy_button_puts_the_raw_token_on_the_clipboard_and_says_so
  # @test:a_copy_the_browser_refuses_says_so_and_the_token_stays
  Scenario: The copy button copies the token, and a copy that failed says so
    Given a token on the screen
    When the operator presses copy
    Then the clipboard holds the raw token and the button says it was copied
    But a browser that refuses the copy gets a line saying to copy it by hand
    And the token stays on the screen

  # @test:a_grant_carries_the_claims_it_shows_in_both_token_formats
  # @test:a_token_signed_through_keyryx_decodes_from_its_middle_segment
  # @test:describe_decision_result_reads_a_token_signed_through_keyryx
  Scenario: A token signed through Keyryx shows what it authorises
    Given wardryx signs its tokens through Keyryx, as three segments
    When the operator grants a hold
    Then the panel shows the agent, the run, the tools and the countdown of that token

  # @test:a_grant_whose_claims_cannot_be_read_still_answers_with_the_raw_token
  # @test:a_token_whose_claims_could_not_be_read_is_still_shown
  Scenario: A token the console cannot read still reaches the operator
    Given a token whose claims this console cannot decode
    When the operator grants the hold
    Then the raw token is shown
    And the panel says it cannot tell what the token is bound to

  # @test:a_deny_answers_with_no_token
  # @test:a_deny_never_answers_with_a_token_even_if_wardryx_sent_one
  # @test:an_approval_already_decided_shows_no_token_a_second_time
  # @test:a_grant_answer_becomes_a_token_and_a_denial_does_not
  Scenario: Only a grant answers with a token, and only the first time
    Given an approval
    When it is denied, or decided a second time
    Then no token is shown

  # @test:the_raw_token_reaches_no_journal_row_no_bus_line_and_no_file
  # @test:a_grant_through_the_router_answers_the_raw_token_and_keeps_no_copy
  # @test:two_hundred_seeds_of_hostile_tokens_never_reach_the_journal_text
  # @test:a_decode_error_never_repeats_what_it_refused
  Scenario: The token reaches no journal row, no bus line and no file
    Given a grant that wrote its console_command
    When every file the console wrote is read back
    Then neither the token nor any segment of it is in any of them
    And a token that could not be decoded leaves no trace of itself either

  # @test:a_granted_token_reaches_no_log_line
  # @test:the_answer_prints_without_the_raw_token
  # @test:a_decide_response_prints_without_its_token
  # @test:the_raw_token_serialises_bare_and_prints_redacted
  Scenario: The token reaches no log line
    Given a console with every log level on
    When a grant runs through the router
    Then the process writes neither the token nor any segment of it
    And a printed answer names the token as redacted

  # @test:the_token_reaches_no_browser_storage_no_url_no_cookie_and_no_console_line
  Scenario: The token reaches no browser storage and no URL
    Given a token on the screen
    When the operator copies it and moves on
    Then no browser storage, cookie, history entry, URL or console line holds it

  # @test:leaving_the_view_drops_the_token_and_coming_back_does_not_restore_it
  # @test:dismissing_drops_the_token_and_it_cannot_be_read_back
  # @test:leaving_felyx_drops_the_token_a_card_showed
  # @test:an_expired_token_is_no_longer_drawn
  Scenario: The token is gone on navigation
    Given a token on the screen
    When the operator leaves the view, or dismisses it
    Then the document holds no copy of it
    And coming back does not bring it back
    And a token past its expiry is no longer drawn at all

  # A grant used to put its panel at the top of the inbox, above the part of the
  # page in view, with nothing saying it was there, and a reload lost the token
  # for good: in the lab on 2026-11-12 two grants were spent that way before a
  # third was copied.
  # @test:a_grant_brings_the_token_into_view_and_puts_the_focus_on_it
  # @test:a_grant_from_a_felyx_card_takes_the_focus_and_asks_before_the_page_goes
  # @test:a_notice_says_a_token_is_on_screen_and_shows_it_again
  # @test:the_notice_counts_the_tokens_not_copied_yet
  Scenario: A grant's token is brought to the operator, not left out of view
    Given the operator scrolled down the inbox to a held call
    When they grant it
    Then the token's panel is scrolled into view and holds the focus
    And a notice fixed to the window says a token is on screen and not copied yet
    And the notice brings the token back into view
    And the notice names no part of the token

  # @test:reloading_the_page_with_an_uncopied_token_asks_first
  # @test:leaving_the_view_with_an_uncopied_token_asks_first_and_staying_keeps_it
  # @test:a_copy_the_browser_refused_still_asks_before_the_page_goes
  # @test:a_token_whose_claims_could_not_be_read_asks_until_it_is_dismissed
  Scenario: Leaving or reloading with a token nobody copied asks first
    Given a token on the screen that has not expired and was not copied
    When the operator reloads the page, closes it, or opens another view
    Then the console asks before the token is lost
    And staying keeps the token on the screen

  # @test:a_copied_or_dismissed_token_lets_the_page_go_without_asking
  # @test:a_token_copied_by_hand_counts_as_copied
  # @test:leaving_the_view_after_the_copy_does_not_ask
  # @test:an_expired_token_neither_asks_nor_raises_the_notice
  # @test:a_token_that_expires_on_screen_stops_asking
  # @test:the_page_is_let_go_once_the_list_is_gone
  Scenario: A token copied, dismissed or expired lets the page go
    Given a token the operator copied by the button or by hand, dismissed, or that expired
    When they leave or reload the page
    Then nothing asks

  # @test:two_grants_in_a_row_keep_both_tokens_on_screen
  # @test:a_second_grant_never_takes_the_place_of_a_first_token
  Scenario: A second grant does not take the place of a first token
    Given a token the operator has not copied yet
    When the operator grants another hold
    Then both tokens are on the screen

  # @test:a_grant_from_a_felyx_card_shows_the_raw_token_to_the_operator
  # @test:felyx_never_receives_the_token_from_a_grant_on_its_own_card
  # @test:the_copilot_crate_cannot_name_the_token_or_the_call_that_mints_it
  Scenario: A grant from a Felyx card reaches the operator and not Felyx
    Given Felyx proposed granting a hold
    When the operator approves the card
    Then the token is shown beside the transcript
    And the transcript, the audit link and the next question do not carry it
    And the copilot crate does not name the token or the call that mints it

  # @test:a_row_shows_why_the_hold_happened_and_the_target_of_the_tool
  # @test:a_decided_row_keeps_the_reason_and_the_target
  # @test:the_queue_carries_the_reason_and_the_call_wardryx_sent
  # @test:approval_dto_carries_the_held_call_and_no_arguments
  # @test:a_held_tool_call_is_read_by_name_target_and_digest
  Scenario: Each row shows the reason for the hold and the target of the tool
    Given a call held with a reason and a target
    When the operator reads the inbox
    Then the row shows both, pending and decided

  # @test:a_row_says_wardryx_did_not_send_the_arguments
  # @test:the_arguments_hover_names_the_digest_a_grant_binds
  Scenario: A row says wardryx did not send the arguments
    Given wardryx records a call by name, target and digest and not its arguments
    When the operator reads the row
    Then the row says the arguments were not sent, in place of a blank
    And the hover names the digest a grant binds

  # @test:a_row_says_when_the_arguments_were_truncated
  # @test:the_approval_trail_carries_the_target_and_whether_the_arguments_were_truncated
  Scenario: A row shows that the arguments were truncated
    Given a call whose arguments the enforcement point cut short
    When the operator reads the row
    Then the row says so, and that a grant binds only the tool and the target
    And the approval trail carries it

  # @test:a_hold_with_no_single_call_says_so_instead_of_leaving_a_blank
  # @test:a_hold_with_no_reason_says_so_instead_of_leaving_a_blank
  # @test:a_target_that_did_not_arrive_is_not_recorded_and_an_empty_one_is_none_stated
  # @test:approval_dto_of_a_hold_with_no_call_says_null
  # @test:a_hold_with_no_tool_call_says_none_and_an_unreadable_one_says_unknown
  Scenario: A row never leaves a blank where the plane said nothing
    Given a hold with no tool call, with no reason, or with a call the console cannot read
    When the operator reads the row
    Then the row says which of those it is

  # @test:a_target_cannot_hide_part_of_itself_from_the_person_reading_it
  # @test:two_hundred_seeds_of_hostile_targets_never_reach_a_row_with_a_hidden_character
  # @test:two_hundred_seeds_of_hostile_contexts_never_cost_the_row
  Scenario: A target cannot hide part of itself from the person deciding
    Given a target an agent chose, with control or direction characters in it
    When the operator reads the row
    Then those characters are written out by code point
    And a hold's context of any shape costs the row nothing

  # @test:a_grant_the_repeat_applies_keeps_the_token_out_of_the_document
  # @test:the_time_a_grant_lasts_carries_the_date_when_it_is_not_today
  # @test:a_grant_answers_with_what_wardryx_said_of_the_kept_grant
  # @test:a_grant_the_repeat_applies_neither_holds_the_page_nor_raises_the_notice
  Scenario: A grant wardryx keeps says the repeat passes, and draws no token
    Given a wardryx that keeps a grant for the agent's repeat of the call
    When the operator grants the hold
    Then the console says the agent's next repeat of the same call passes once, and until when
    And it says a changed call is held again
    And the raw token is nowhere in the document, and leaving the page asks nothing

  # @test:the_token_of_a_retry_grant_is_in_no_document_store_address_log_or_export
  # @test:a_felyx_grant_the_repeat_applies_shows_no_token_and_follows_the_list
  Scenario: The token of a kept grant reaches no store, address, log or export
    Given a kept grant
    When the operator exports the approval trail and reads the page
    Then no storage, cookie, address, console line or exported file holds the token

  # @test:asking_for_the_token_by_hand_shows_it_with_its_safeguards_and_says_one_use
  Scenario: A person can still ask for the token by hand
    Given a kept grant
    When the operator asks for the token
    Then it is shown with its header, its countdown, its notice and the question before leaving
    And the console says both ways open the same single use

  # @test:the_queue_carries_every_grant_state_and_never_a_token
  # @test:a_grant_wardryx_reads_as_spent_says_so_and_offers_no_token
  # @test:the_clock_alone_never_reads_a_waiting_grant_as_expired
  # @test:a_state_this_console_does_not_know_is_shown_as_unknown_never_as_redeemed
  # @test:a_list_that_no_longer_says_what_became_of_a_grant_reads_as_unknown
  # @test:the_approval_trail_carries_what_became_of_a_kept_grant
  Scenario: What became of a grant is what wardryx's list says
    Given a kept grant
    When wardryx's list reads it as redeemed, cancelled or expired
    Then the console says which, and offers no token for it
    But a state the console does not know reads as unknown, never as redeemed
    And the browser's clock alone never turns a waiting grant into an expired one

  # @test:anything_but_a_readable_retry_grant_shows_the_token_as_before
  # @test:an_older_wardryx_or_a_grant_that_cannot_be_read_says_nothing_and_costs_no_row
  Scenario: Anything but a readable kept grant behaves as before
    Given a wardryx that is older, delivers by token, or says something unknown
    When the operator grants a hold
    Then the raw token is shown once, as before

  # @test:the_decided_row_says_the_repeat_passes_once_and_can_take_the_grant_back
  # @test:cancelling_a_grant_asks_wardryx_to_cancel_it_and_journals_it
  # @test:a_refused_cancel_says_why_in_wardryxs_words_and_is_journaled
  # @test:an_id_cannot_address_another_route
  # @test:cancelling_a_grant_is_an_approver_act_with_the_ceremony
  Scenario: A grant nobody used can be taken back
    Given a grant that waits for the agent's repeat
    When the operator cancels it, with a passkey
    Then wardryx is asked to cancel it and the attempt is journaled
    And the console reads it as cancelled
    But a grant already used is refused in wardryx's own words

  # @test:cancelling_with_an_approver_key_needs_the_passkey_a_decision_needs
  # @test:a_passkey_confirmed_cancel_goes_through_with_an_approver_key
  Scenario: A grant is taken back only by what could have decided it
    Given a console with an approver key file
    When a session with no passkey confirmation asks to take a grant back
    Then it is refused before wardryx is asked, and the refusal is journaled

  # @test:a_waiting_grant_can_be_taken_back_from_its_panel_under_its_own_name
  # @test:a_refused_take_back_reads_the_list_again_and_keeps_the_error_in_sight
  # @test:a_cancellation_wardryx_could_not_record_can_still_be_finished
  # @test:a_recorded_cancellation_offers_nothing_more_to_finish
  Scenario: A take-back that did not go through is said and can be followed up
    Given a grant that waits for the agent's repeat
    When wardryx refuses to take it back
    Then the page says why, reads the list again and keeps the reason in sight
    And a cancellation wardryx could not record can still be finished

  # @test:an_older_read_that_arrives_late_neither_wins_nor_redraws_the_token
  # @test:a_list_read_before_the_decision_does_not_make_the_grant_unknown
  # @test:a_token_wardryx_reads_as_spent_is_dropped_from_the_page_for_good
  # @test:felyx_stops_reading_the_list_once_the_grant_is_spent
  # @test:felyx_says_when_the_state_of_a_grant_could_not_be_refreshed
  # @test:a_grant_whose_state_could_not_be_refreshed_says_so
  Scenario: The newest word of the list stands, and a spent token leaves the page
    Given a kept grant the view follows
    When an older answer of the list arrives late
    Then it changes nothing
    And a token the list reads as spent is dropped from the view's memory
    But a list that could not be read again is said to be what was last read

  # @test:felyx_reads_only_the_known_fields_of_a_kept_grant
  Scenario: Felyx reads nothing of a grant but the fields the console knows
    Given a wardryx that puts something more beside the grant
    When Felyx lists the approvals
    Then only the known fields reach the model

  # @test:a_change_of_state_is_announced_in_a_live_region_that_was_already_there
  # @test:focus_stays_on_the_grant_when_the_list_hides_the_token_it_showed
  Scenario: A change of a grant's state is announced and keeps the focus
    Given a kept grant on screen
    When the list reads it as spent
    Then a live region says so, and the focus stays on the grant

