-- A shared cohort and identical facet predicates power both charts and drill-downs.
-- Only CTEs referenced by a specific query are evaluated.
WITH RECURSIVE
f(v) AS (VALUES(json(?1))),
base AS (
    SELECT a.id,a.company,a.position,a.status,a.archived,a.reason,a.rating,a.company_rating,trim(a.source) AS source,trim(a.resume) AS resume, coalesce(nullif(a.applied_on,''),a.submitted_on) AS day,
        CASE WHEN a.applied_on='' THEN (SELECT id FROM events WHERE application_id=a.id AND status='applied' ORDER BY id LIMIT 1) END AS submission_id,
        coalesce((SELECT snapshot FROM stage_versions WHERE application_id=a.id ORDER BY id DESC LIMIT 1),'[]') AS snapshot
    FROM applications a, f
    WHERE coalesce(nullif(a.applied_on,''),a.submitted_on) IS NOT NULL
      AND (v->>'from' IS NULL OR coalesce(nullif(a.applied_on,''),a.submitted_on)>=v->>'from')
      AND (v->>'until' IS NULL OR coalesce(nullif(a.applied_on,''),a.submitted_on)<=v->>'until')
      AND (v->>'company' IS NULL OR instr(fold(company),fold(v->>'company'))>0)
      AND (v->>'position' IS NULL OR instr(fold(position),fold(v->>'position'))>0)
      AND (v->>'grade' IS NULL OR fold(trim(grade))=fold(v->>'grade'))
      AND (v->>'source' IS NULL OR fold(trim(source))=fold(v->>'source'))
      AND (v->>'resume' IS NULL OR fold(trim(resume))=fold(v->>'resume'))
      AND (v->>'workMode' IS NULL OR fold(trim(work_mode))=fold(v->>'workMode'))
      AND (v->>'location' IS NULL OR instr(fold(location),fold(v->>'location'))>0)
      AND (v->>'tag' IS NULL OR EXISTS (SELECT 1 FROM json_each('['||replace(json_quote(tags),',','","')||']') t WHERE fold(trim(t.value))=fold(v->>'tag')))
      AND (v->>'currency' IS NULL OR upper(trim(currency))=upper(v->>'currency'))
      AND (v->>'minSalary' IS NULL OR ((salary_min IS NOT NULL OR salary_max IS NOT NULL) AND (salary_max IS NULL OR salary_max>=v->>'minSalary')))
      AND (v->>'maxSalary' IS NULL OR ((salary_min IS NOT NULL OR salary_max IS NOT NULL) AND (salary_min IS NULL OR salary_min<=v->>'maxSalary')))
      AND (v->>'minRating' IS NULL OR rating>=v->>'minRating')
),
cohort AS (
    SELECT b.* FROM base b, f
    WHERE (v->>'stage' IS NULL OR EXISTS (SELECT 1 FROM json_each(b.snapshot) s WHERE fold(trim(s.value->>'name'))=fold(v->>'stage')))
      AND (v->>'reason' IS NULL OR instr(fold(b.reason),fold(v->>'reason'))>0 OR EXISTS (
        SELECT 1 FROM json_each(b.snapshot) s WHERE s.value->>'state'='failed' AND instr(fold(coalesce(s.value->>'reason','')),fold(v->>'reason'))>0))
),
events_in AS (
    SELECT c.id AS app,e.id,e.status,date(e.created_at,'unixepoch','localtime') AS eday
    FROM cohort c JOIN events e ON e.application_id=c.id
    WHERE e.status NOT IN ('archived','restored')
),
flags AS (
    SELECT e.app,max(e.status IN ('offer','accepted','declined')) AS offered,
        max(CASE WHEN e.status='invited' AND (CASE WHEN c.submission_id IS NULL THEN e.eday>=c.day ELSE e.id>c.submission_id END) THEN 1 ELSE 0 END) AS submitted_invited,
        max(e.status='invited') AS invited, max(e.status='interviewed') AS interviewed, max(e.status='accepted') AS accepted,
        min(CASE WHEN e.status='invited' THEN e.id END)<max(CASE WHEN e.status='interviewed' THEN e.id END) AS invite_interview,
        min(CASE WHEN e.status='interviewed' THEN e.id END)<max(CASE WHEN e.status IN ('offer','accepted','declined') THEN e.id END) AS interview_offer,
        min(CASE WHEN e.eday>=c.day AND (c.submission_id IS NULL OR e.id>c.submission_id) AND e.status IN ('invited','scheduled','interviewed','task','negotiation','offer','accepted','declined','rejected') THEN e.eday END) AS reply,
        min(CASE WHEN e.eday>=c.day AND (c.submission_id IS NULL OR e.id>c.submission_id) AND e.status IN ('offer','accepted','declined') THEN e.eday END) AS offer_day
    FROM events_in e JOIN cohort c ON c.id=e.app GROUP BY e.app
),
facts AS (
    SELECT c.id,c.company,c.position,c.day,c.source,c.resume,coalesce(h.submitted_invited,0) AS submitted_invited,coalesce(h.invited,0) AS invited,
        coalesce(h.interviewed,0) AS interviewed,coalesce(h.accepted,0) AS accepted,
        coalesce(h.invite_interview,0) AS invite_interview,coalesce(h.interview_offer,0) AS interview_offer,coalesce(h.offered,0) AS offered,
        cast(julianday(h.reply)-julianday(c.day) AS integer) AS wait,
        cast(julianday(h.offer_day)-julianday(c.day) AS integer) AS offer_wait,
        CASE WHEN c.status='rejected' THEN 'rejected' WHEN c.status IN ('declined','withdrawn') THEN 'withdrawn'
        WHEN c.status='accepted' THEN 'accepted' WHEN c.status='silent' THEN 'silent' WHEN c.status='closed' THEN 'closed'
        WHEN c.archived THEN 'archived' ELSE 'open' END AS outcome
    FROM cohort c LEFT JOIN flags h ON h.app=c.id
),
stage_rows AS (
    SELECT c.id AS app,s.key AS idx,trim(s.value->>'name') AS name,s.value->>'state' AS state,
        s.value->>'kind' AS kind, s.value->>'minutes' AS minutes, s.value->>'preparation' AS preparation,
        s.value->>'rating' AS performance,s.value->>'interview_rating' AS interview_rating,
        trim(coalesce(s.value->>'questions','')) AS questions,trim(coalesce(s.value->>'reason','')) AS reason,
        CASE WHEN s.value->>'minutes'>0 THEN
            (unixepoch(s.value->>'feedback_at')-unixepoch(s.value->>'scheduled')-60*(s.value->>'minutes'))/3600.0 END AS hours
    FROM cohort c JOIN json_each(c.snapshot) s
),
st AS (
    SELECT *,state IN ('passed','failed') AS decided FROM stage_rows
),
flows AS (
    SELECT app,status AS dest,lag(status) OVER(PARTITION BY app ORDER BY id) AS src FROM events_in
),
paths AS (
    SELECT app,name,state,lag(name) OVER(PARTITION BY app ORDER BY idx) AS prev,
        lag(state) OVER(PARTITION BY app ORDER BY idx) AS prev_state FROM st WHERE state!='skipped'
),
terms AS (
    SELECT o.application_id AS app,upper(trim(o.currency)) AS currency,o.basis,o.salary
    FROM cohort c JOIN offers o ON o.application_id=c.id WHERE o.salary IS NOT NULL AND trim(o.currency)!='' AND o.basis IN ('gross','net')
),
reviews AS (
    SELECT id AS app,'vacancy' AS dim,rating AS score FROM cohort WHERE rating IS NOT NULL
    UNION ALL SELECT c.id,'company',coalesce(p.rating,c.company_rating) FROM cohort c LEFT JOIN company_profiles p ON p.company=c.company WHERE coalesce(p.rating,c.company_rating) IS NOT NULL
    UNION ALL SELECT c.id,'offer',o.rating FROM cohort c JOIN offers o ON o.application_id=c.id WHERE o.rating IS NOT NULL
    UNION ALL SELECT app,'interview',interview_rating FROM st WHERE interview_rating IS NOT NULL
    UNION ALL SELECT app,'preparation',preparation FROM st WHERE preparation IS NOT NULL
    UNION ALL SELECT app,'performance',performance FROM st WHERE performance IS NOT NULL
),
reasons AS (
    SELECT id AS app,trim(reason) AS name,CASE WHEN status='rejected' THEN 'employer' ELSE 'candidate' END AS party
    FROM cohort WHERE status IN ('rejected','withdrawn','declined') AND trim(reason)!=''
    UNION SELECT app,reason,'stage' FROM st WHERE state='failed' AND reason!=''
),
lines(app,idx,line,rest) AS (
    SELECT app,idx,'',questions||char(10) FROM st WHERE questions!='' AND kind='interview' AND decided
    UNION ALL SELECT app,idx,trim(substr(rest,1,instr(rest,char(10))-1),char(13)||char(9)||' '),substr(rest,instr(rest,char(10))+1)
    FROM lines WHERE rest!=''
),
questions AS (
    SELECT app,idx,fold(line) AS key,min(line) AS name FROM lines WHERE line!='' GROUP BY app,idx,fold(line)
),
waits AS (
    SELECT id,wait,CASE WHEN wait=0 THEN '0' WHEN wait<=3 THEN '1-3' WHEN wait<=7 THEN '4-7'
    WHEN wait<=14 THEN '8-14' ELSE '15+' END AS bucket FROM facts WHERE wait IS NOT NULL
),
ordered AS (
    SELECT wait,row_number() OVER(ORDER BY wait,id) AS i,count(*) OVER() AS n FROM waits
)
