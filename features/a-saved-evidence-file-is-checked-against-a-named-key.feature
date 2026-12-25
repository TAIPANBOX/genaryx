Feature: A saved evidence file is checked against the key the operator names

  A Qryx evidence file carries its signature and the public key that made it, so
  anyone who rewrites the file can sign it again with a key of their own. Only
  the key the operator expects answers who signed it.

  # @test:verify_evidence_reads_the_exit_code_as_the_verdict
  # @test:the_named_signer_reaches_qryx
  # @test:a_verified_file_says_verified_with_the_message
  Scenario: The expected key is named
    Given a saved evidence file and the fingerprint of the key it should be signed by
    When the operator verifies it
    Then Qryx is given that fingerprint as --signer
    And the console says VERIFIED only when Qryx says that key signed it

  # @test:a_file_checked_against_no_key_is_never_verified
  # @test:a_file_checked_with_no_key_named_says_the_signer_was_not_checked
  Scenario: No key is named
    Given a saved evidence file and no fingerprint
    When the operator verifies it
    Then the console says the signer was not checked, with any version of Qryx
    And it never says VERIFIED
