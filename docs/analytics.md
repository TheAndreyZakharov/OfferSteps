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
in recorded status history. For the first transition, an explicit submission date has day precision:
only same-day or later invitations qualify. Without that override, an
invitation must follow the first submission event in recorded order when
that event is available; an undated event cannot be inferred. A prior
invitation may still count as a recorded milestone, but not as forward
conversion. Response/offer delays likewise exclude pre-submission records.
Accepting an offer counts as both receiving and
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

## Compare résumé versions

To compare two versions of the same résumé, set **This page** to the first
version in Analytics. Open **Compare résumés** and add the second version.
You can add two comparison series beside the primary one without changing
the global profile or other pages. All series use the same submission dates,
source and free-text résumé filter. The role/version selection uses the
application’s explicit assignment, not a guess from its text label.

Switch between funnel milestones and offers by submission month, in counts
or as a share of each cohort’s own submissions. A missing monthly denominator
leaves a gap; it does not mean a zero offer rate. The table retains exact
counts and denominators when a series is hidden on the chart. Select a
nonzero count or chart point to see the underlying applications. An entire
role includes its versions, so those series must not be added together.
Small samples are flagged; a higher observed rate is not evidence that
changing the résumé caused more offers.

## Application insights

The **Application insights** panel has its own submission cohort and controls;
it does not modify the funnel above it. Date bounds are inclusive. Combine
company/role/location/reason substrings with exact grade, source, résumé,
work arrangement, stage name or tag (case-insensitive). Minimum rating is
the current vacancy score. Salary ranges overlap the advertised interval;
enter its currency. A single known bound represents an open-ended range.
The range is not a filter on offer pay or salary expectations.

Pin a cohort, change filters and apply to compare two periods, résumés or
strategies. With both dates set, **Compare previous period** selects the
immediately preceding interval of the same number of calendar days. Cohorts
can overlap. Comparisons are descriptive, not evidence of a causal effect.

- Response and offer times use local calendar days from submission, not
  working days. The first recorded invitation, scheduled/completed interview,
  assignment, negotiation, offer/decision or employer rejection on or after
  submission is evidence of a response. This measures when an interaction
  was **recorded**, not when a reply reached an inbox. Review, no response,
  candidate withdrawal and arbitrary custom statuses are not reply evidence.
  A same-day observation is zero. Missing observations are excluded from the
  mean and median; the sample size stays visible. Offer conversion counts
  applications, not status events.
- Stage measures use only each card's latest stage list. A missing list is
  zero stages for the mean stage count; a missing individual score or time is
  not a zero. Pass/fail rates use *decided* stage entries only, excluding
  skipped and unfinished stages. Stage share counts distinct applications;
  an application may have several entries with the same stage name.
  Adjacent conversion follows recorded list order after omitting skipped
  stages; the denominator is all applications that passed the earlier stage.
- Stage duration uses positive minutes on passed/failed entries. Interview
  totals and means restrict this further to stages explicitly classified as
  interviews. Older unclassified stages are not guessed from their name.
  Feedback time uses local wall-clock hours from scheduled start plus
  recorded duration until the explicitly entered feedback timestamp; missing
  or negative intervals are excluded. No-response cases have no invented
  latency. Stage failure is not automatically an employer rejection.
- Outcomes are mutually exclusive current states. Terminal states take
  precedence over archive; other archived records are not open. The flow
  shows direct successive *different* statuses in event order, skipping
  administrative archive/restore events; each card counts once per edge.
  The trend is by month of submission, including the eventual offer count
  within that cohort, not offers issued during that month.
- Offer averages use actual monthly pay, grouped by explicit currency **and**
  gross/net basis. They exclude unknown basis/currency rather than mixing
  incomparable amounts. Company scores prefer the company profile, falling
  back to the application score, and are weighted by application. Interview,
  preparation and performance scores are per stage. The scatterplot requires
  both preparation and performance on the same entry.
- Reasons distinguish recorded employer/candidate outcomes from failed
  stages. Each application counts once per reason and category. Questions
  are compared one nonblank line at a time, case-insensitively, once per
  completed stage explicitly marked as an interview. Questions prepared for
  future stages or recorded on assignments are not counted. Text stays
  local. Repeated questions can correspond to fewer
  distinct applications in the drill-down.
- The response histogram, monthly trend, flow, outcome ring, calendar heatmap,
  score scatterplot, ranked bars and stage tables open their contributing
  applications. The report returns bounded chart groups (12 reasons,
  questions, flow links or stage pairs; 20 pay groups; 30 stage names; 24
  months; 91 days). Detail rows load 30 at a time. Small samples and weak
  results are signals to inspect, never proof of an ATS rejection.

The filtered funnel and the source/résumé comparisons inside **Application
insights** use the same advanced filters as the charts (up to 20 groups per
comparison). The **Completed interviews** card counts completed interview
entries even if duration is missing; the time cards require measured
minutes. Selecting a time card opens distinct applications contributing to
that measure, not one duplicate row per interview.

## Visual funnel and current application map

The funnel's tapered bands use width at their top edge proportional to each
historical milestone count. A band can widen again when a card records a
later milestone without an earlier event. The adjacent percentage is based
on evidence in recorded event order, not on a subtraction of two counts.
Hover or focus a band for its exact count/share and adjacent conversion;
select it to open its paginated application list.

The second graph answers a different question: **where are submitted
applications now?** Each card occurs exactly once, including archived and
finished records. The current status maps to an explicit phase: applied or
under review; invited or interview scheduled; interview completed, feedback
pending, test assignment or negotiation; offer decision; accepted offer.
Saved or custom statuses without an explicit phase form their own group.
For finished or archived cards, the graph uses their last known recorded
phase (the submission itself is evidence of the first phase); acceptance
and decline identify the offer phases directly. These counts are not
inferred from gaps in cumulative milestones.

In active, classified phases the date rule uses the latest recorded
submission day, status event (excluding archive/restore), stage-list
revision or explicitly recorded last-contact date, ignoring future activity
dates. With no incomplete dated stage or decision deadline, a card enters
**No updates** after at least the selected number of local calendar days
(default 14). This is a review signal, not proof that an employer stalled.
An incomplete stage or offer deadline dated today or later is shown as
**Upcoming date**, not stale. A past date without a recorded completion
is shown separately as **Past date, not marked done**. If several incomplete
stages have dates, the earliest is checked. Terminal outcomes and archive
remain separate from these active states.

Each full dot represents one submitted card for cohorts of up to 200;
above that size, the graph prints a shared applications-per-dot scale and
uses proportionally filled final dots for remainders. Exact counts remain
visible at every phase and state, regardless of dot scale. Selecting a
group opens its contributing cards, using the same period, source, résumé,
threshold and local as-of date as the chart.
