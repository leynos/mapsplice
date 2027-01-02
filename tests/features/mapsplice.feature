Feature: Mapsplice roadmap editing

  Scenario: Append emits the rewritten roadmap to stdout
    Given the target roadmap with two phases
    And the phase fragment roadmap
    When I append the phase fragment
    Then the command succeeds
    And stdout contains the appended phase as phase 3
    And the target file remains unchanged

  Scenario: Insert before a phase renumbers later phases and dependencies
    Given the target roadmap with two phases
    And the phase fragment roadmap
    When I insert the phase fragment before phase 2
    Then the command succeeds
    And stdout renumbers phase two to phase 3 and rewrites its dependency

  Scenario: Insert after a task renumbers later tasks within the step
    Given the target roadmap with one step and two tasks
    And the task fragment roadmap
    When I insert the task fragment after task 1.1.1
    Then the command succeeds
    And stdout renumbers the old second task to 1.1.3

  Scenario: Delete removes an addressed phase and rewrites downstream identifiers
    Given the target roadmap with three phases
    When I delete phase 2
    Then the command succeeds
    And stdout removes phase 2 and rewrites the remaining dependency to 2.1.1

  Scenario: Delete preserves scoped_reference incidental numbers while rewriting Requires dependencies
    Given the target roadmap with scoped reference text
    When I delete phase 1
    Then the command succeeds
    And stdout preserves scoped_reference incidental numbers and rewrites Requires dependencies

  Scenario: Delete preserves adversarial reference text while rewriting Requires dependencies
    Given the target roadmap with adversarial reference text
    When I delete phase 1
    Then the command succeeds
    And stdout preserves adversarial references and rewrites Requires dependencies

  Scenario: Replace swaps a phase with multiple phases from a fragment file
    Given the target roadmap with two phases
    And the replacement fragment roadmap
    When I replace phase 2 with the replacement fragment
    Then the command succeeds
    And stdout contains replacement phases 2 and 3

  Scenario: Replace edits a depended-upon task in place without stranding its consumer
    Given the target roadmap with a depended-upon task
    And the fragment reproducing the depended-upon task
    When I replace the depended-upon task in place
    Then the command succeeds
    And the target file shows the checked-off task and keeps the consumer's clause

  Scenario: A renumbered replacement of a depended-upon task is rejected in place
    Given the target roadmap with a depended-upon task
    And the fragment renumbering the depended-upon task
    When I try to replace the depended-upon task in place
    Then the command fails
    And stdout is empty
    And stderr mentions dangling dependency anchor 1.1.2
    And the target file remains unchanged

  Scenario: In-place mode rewrites the target file and emits no roadmap body
    Given the target roadmap with two phases
    When I delete phase 1 in place
    Then the command succeeds
    And stdout is empty
    And the target file now starts with phase 1 titled Phase two

  Scenario: Dangling dependency reference fails in place without rewriting target
    Given the target roadmap with a dangling dependency reference
    And the phase fragment roadmap
    When I try to append the phase fragment in place
    Then the command fails
    And stdout is empty
    And stderr mentions dangling dependency anchor 99.1.1
    And the target file remains unchanged

  Scenario: Level mismatch returns a clear failure
    Given the target roadmap with two phases
    And the task fragment roadmap
    When I try to insert the mismatched fragment before phase 2
    Then the command fails
    And stderr mentions the phase versus task mismatch

  Scenario: Missing anchor returns a clear failure
    Given the target roadmap with two phases
    When I try to delete missing phase 99
    Then the command fails
    And stderr mentions that anchor 99 was not found

  Scenario: Missing anchor fails in place without rewriting target
    Given the target roadmap with two phases
    When I try to delete missing phase 99 in place
    Then the command fails
    And stdout is empty
    And stderr mentions that anchor 99 was not found
    And the target file remains unchanged

  Scenario: Export writes versioned JSON and preserves the roadmap
    Given the target roadmap for export
    When I export the roadmap as JSON
    Then the command succeeds
    And stdout contains the exported format version
    And the target file remains unchanged

  Scenario: Export skips comment-only HTML without dropping surrounding content
    Given a target roadmap with HTML comments
    When I export the roadmap as JSON
    Then the command succeeds
    And stdout contains the phase introduction
    And stdout does not contain the HTML comments
    And the target file remains unchanged

  Scenario: Export check succeeds silently without modifying either file
    Given the target roadmap for export
    And a committed JSON export for the target
    When I check the committed JSON export
    Then the command succeeds
    And stdout is empty
    And the roadmap and export files remain unchanged by the command

  Scenario: Export check reports a changed task title
    Given the target roadmap for export
    And a committed JSON export for the target
    When I change a task title and check the export
    Then the command fails
    And stderr names the changed task
    And the roadmap and export files remain unchanged by the command

  Scenario: Export check reports a changed dependency
    Given the target roadmap for export
    And a committed JSON export for the target
    When I change a dependency and check the export
    Then the command fails
    And stderr names the changed dependency
    And the roadmap and export files remain unchanged by the command

  Scenario: Export check reports a changed checkbox
    Given the target roadmap for export
    And a committed JSON export for the target
    When I change a checkbox and check the export
    Then the command fails
    And stderr names the changed checkbox state
    And the roadmap and export files remain unchanged by the command

  Scenario: Complete ticks a task in the preview without touching the file
    Given the target roadmap with one step and two tasks
    When I complete task 1.1.1
    Then the command succeeds
    And stdout ticks task 1.1.1 and leaves the other task open
    And the target file remains unchanged

  Scenario: Complete in place adds the done marker before terminal punctuation
    Given the target roadmap with one step and two tasks
    When I complete task 1.1.1 in place with the done marker
    Then the command succeeds
    And stdout is empty
    And the target file ticks task 1.1.1 and marks it done before the full stop

  Scenario: Completing an already completed task changes nothing
    Given the target roadmap with a completed task
    When I complete task 1.1.1 in place with the done marker
    Then the command succeeds
    And stdout is empty
    And the target file remains unchanged

  Scenario: Previewing an already completed task prints the unchanged roadmap
    Given the target roadmap with a completed task
    When I complete task 1.1.1
    Then the command succeeds
    And stdout prints the completed task 1.1.1 and leaves the other task open
    And the target file remains unchanged

  Scenario: Complete rejects a step anchor because a step has no checkbox
    Given the target roadmap with one step and two tasks
    When I try to complete step 1.1
    Then the command fails
    And stderr mentions that anchor 1.1 has no checkbox

  Scenario: Export records an external design-document requirement
    Given the target roadmap with an external design-document requirement
    When I export the roadmap as JSON
    Then the command succeeds
    And stdout records the external requirement RFC-0002 G1
    And the target file remains unchanged

  Scenario: A renumbering edit preserves an external design-document reference
    Given the target roadmap with an external design-document requirement
    When I delete phase 1
    Then the command succeeds
    And stdout preserves the external reference and rewrites the roadmap anchor
    And the target file remains unchanged

  Scenario: Complete ticks an unnumbered detail in place with the done marker
    Given the target roadmap with unnumbered checkbox details
    When I complete detail 1 of task 1.1.1 in place with the done marker
    Then the command succeeds
    And stdout is empty
    And the target file ticks detail 1 and leaves detail 2 open

  Scenario: Complete rejects an out-of-range unnumbered detail
    Given the target roadmap with unnumbered checkbox details
    When I try to complete detail 3 of task 1.1.1
    Then the command fails
    And stderr mentions that task 1.1.1 has two unnumbered details

  Scenario: Anchor-free Requires clause warns without blocking an in-place edit
    Given the target roadmap with an anchor-free Requires clause in task 1.1.2
    When I delete task 1.1.1 in place
    Then the command succeeds
    And stdout is empty
    And stderr warns that task 1.1.1 (was 1.1.2) has an anchorless clause at line 10, column 5
    And the target file keeps the anchor-free clause under task 1.1.1

  Scenario: Anchor-free Requires clause warns while previewing to stdout
    Given the target roadmap with an anchor-free Requires clause in task 1.1.2
    And the phase fragment roadmap
    When I append the phase fragment
    Then the command succeeds
    And stdout contains the anchor-free clause unchanged
    And stderr warns that task 1.1.2 has an anchorless Requires clause at line 10, column 5

  Scenario: Anchor-free Requires clause in a fragment names the fragment
    Given the target roadmap with one step and two tasks
    And the task fragment roadmap with an anchor-free Requires clause
    When I insert the task fragment after task 1.1.1
    Then the command succeeds
    And stderr warns about the fragment file for task 1.1.2 (was 1.1.1)

  Scenario: Roadmap with only anchored Requires clauses emits no warnings
    Given the target roadmap with scoped reference text
    When I delete phase 1
    Then the command succeeds
    And stderr is empty

  Scenario: Failed edit reports only the error, not anchor-free warnings
    Given the target roadmap with an anchor-free clause and a dangling dependency reference
    And the phase fragment roadmap
    When I try to append the phase fragment in place
    Then the command fails
    And stderr mentions dangling dependency anchor 99.1.1
    And stderr contains no warning lines
    And the target file remains unchanged

  Scenario: Level mismatch with an anchor-free fragment reports only the error
    Given the target roadmap with two phases
    And the task fragment roadmap with an anchor-free Requires clause
    When I try to insert the mismatched fragment before phase 2
    Then the command fails
    And stderr mentions the phase versus task mismatch
    And stderr contains no warning lines

  Scenario: Missing anchor with an anchor-free clause reports only the error
    Given the target roadmap with an anchor-free Requires clause in task 1.1.2
    When I try to delete missing phase 99
    Then the command fails
    And stderr mentions that anchor 99 was not found
    And stderr contains no warning lines

  Scenario: Completing a task does not diagnose anchor-free clauses
    Given the target roadmap with an anchor-free Requires clause in task 1.1.2
    When I complete task 1.1.1 in place with the done marker
    Then the command succeeds
    And stderr is empty

  Scenario: Completing a multibyte title wraps the done marker at its character column
    Given the target roadmap with a multibyte title and a citation
    When I complete task 1.1.1 in place with the done marker
    Then the command succeeds
    And stdout is empty
    And stderr is empty
    And the target file wraps the done marker at the six-space hanging indent

  Scenario: Completing a task preserves mixed footnote endings byte for byte
    Given the target roadmap with a wrapping title and mixed footnote endings
    When I complete task 1.1.1 in place with the done marker
    Then the command succeeds
    And stdout is empty
    And stderr is empty
    And the target file keeps the mixed footnote endings byte for byte
