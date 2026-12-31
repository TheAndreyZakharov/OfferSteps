# Recruitment analytics

The funnel groups applications by their submission date. An explicit date
on the card takes precedence over the local date of the first recorded
submission. Both date bounds are inclusive. Cards without either date are
excluded from the funnel and remain available in the all-time overview.

Each card contributes at most once per milestone. An accepted or declined
offer implies an offer was received. An offer alone does not imply that the
candidate was invited or interviewed. The interview milestone uses the
completed interview status. Custom stage names do not classify an event.

The overall rate divides a milestone count by the number of submitted cards.
The adjacent rate uses the previous milestone count as its denominator. The
numerator counts cards reaching the next milestone after the previous one
in recorded status history. Accepting an offer counts as both receiving and
accepting it. An undefined rate is shown as a dash. A card can skip steps,
so later milestone totals can exceed earlier totals.

Archived cards remain in historical cohorts. Open processes exclude archived
cards, closed processes, accepted offers, withdrawals, declines, rejections
and no-response statuses. The other outcome counts reflect the current
status, including archived cards. No response does not establish a rejection.

Source and resume comparisons use the currently saved values, trimmed of
surrounding spaces. Selecting a group filters the entire cohort. Empty values
form a separate group. The list of cards for each milestone is paginated.

The first submission event stores its local day at write time. Previously
recorded timestamps are converted once using the local zone at migration.
Changing time zone afterwards leaves the recorded day unchanged. Clearing
a manually entered date falls back to the original submission day.
