-- Current phase is not a historical milestone. Every submitted card is
-- classified exactly once, without imputing an invitation or interview.
, progress_clock(today,threshold) AS (VALUES(date(?5),?6)),
progress_cards AS MATERIALIZED (
 SELECT s.id,s.company,s.position,s.applied,s.status,s.archived,
        a.last_contact,
        (SELECT date(max(created_at),'unixepoch','localtime') FROM events
           WHERE application_id=s.id AND status NOT IN ('archived','restored')) AS history_day,
        (SELECT status FROM events WHERE application_id=s.id AND status IN
            ('applied','review','invited','scheduled','interviewed','waiting','task','negotiation','offer','accepted','declined')
          ORDER BY id DESC LIMIT 1) AS prior_status,
        v.snapshot,date(v.created_at,'unixepoch','localtime') AS stage_day,o.deadline
 FROM selected s JOIN applications a ON a.id=s.id
 LEFT JOIN stage_versions v ON v.id=(SELECT id FROM stage_versions WHERE application_id=s.id ORDER BY id DESC LIMIT 1)
 LEFT JOIN offers o ON o.application_id=s.id
),
phase_status AS (
 SELECT p.*,today,threshold,
   CASE WHEN status IN ('accepted','declined','applied','review','invited','scheduled','interviewed','waiting','task','negotiation','offer') THEN status
        WHEN archived OR status IN ('rejected','withdrawn','silent','closed') THEN coalesce(prior_status,'applied')
        ELSE status END AS phase_key,
   max(coalesce(CASE WHEN applied<=today THEN applied END,''),coalesce(CASE WHEN history_day<=today THEN history_day END,''),
       coalesce(CASE WHEN stage_day<=today THEN stage_day END,''),coalesce(CASE WHEN date(last_contact)<=today THEN date(last_contact) END,'')) AS last_activity,
   CASE WHEN status='offer' THEN nullif(date(deadline),'')
        WHEN status IN ('applied','review','invited','scheduled','interviewed','waiting','task','negotiation') THEN
          (SELECT min(date(j.value->>'scheduled')) FROM json_each(snapshot) j
            WHERE j.value->>'state' IN ('pending','scheduled') AND date(j.value->>'scheduled') IS NOT NULL)
   END AS planned_day
 FROM progress_cards p CROSS JOIN progress_clock
),
phases AS (
 SELECT *,CASE phase_key WHEN 'applied' THEN 0 WHEN 'review' THEN 0
    WHEN 'invited' THEN 1 WHEN 'scheduled' THEN 1
    WHEN 'interviewed' THEN 2 WHEN 'waiting' THEN 2 WHEN 'task' THEN 2 WHEN 'negotiation' THEN 2
    WHEN 'offer' THEN 3 WHEN 'declined' THEN 3 WHEN 'accepted' THEN 4 ELSE 5 END AS phase
 FROM phase_status
),
classified AS (
 SELECT *,CASE WHEN status='accepted' THEN 'accepted'
      WHEN status='rejected' THEN 'rejected' WHEN status IN ('withdrawn','declined') THEN 'withdrawn'
      WHEN status='silent' THEN 'silent' WHEN status='closed' THEN 'closed' WHEN archived THEN 'archived'
      WHEN phase=5 THEN 'unmapped'
      WHEN planned_day<today THEN 'overdue' WHEN planned_day>=today THEN 'scheduled'
      WHEN last_activity!='' AND julianday(today)-julianday(last_activity)>=threshold THEN 'stale'
      ELSE 'active' END AS bucket
 FROM phases
)
