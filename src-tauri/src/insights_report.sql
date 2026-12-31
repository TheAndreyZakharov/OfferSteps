SELECT json_object(
    'summary',json_object(
        'submitted',count(*),'offers',count(*) FILTER (WHERE offered),'replyN',count(wait),'replyMean',avg(wait),
        'replyMedian',(SELECT avg(wait) FROM ordered WHERE i IN ((n+1)/2,(n+2)/2)),
        'offerN',count(offer_wait),'offerMean',avg(offer_wait),
        'meanStages',(SELECT avg(json_array_length(snapshot)) FROM cohort),
        'completedInterviews',(SELECT count(*) FROM st WHERE kind='interview' AND decided),
        'interviewN',(SELECT count(*) FROM st WHERE kind='interview' AND decided AND minutes>0),
        'interviewMean',(SELECT avg(minutes) FROM st WHERE kind='interview' AND decided AND minutes>0),
        'interviewSum',(SELECT sum(minutes) FROM st WHERE kind='interview' AND decided AND minutes>0)),
    'milestones',json_array(count(*),count(*) FILTER(WHERE invited),count(*) FILTER(WHERE interviewed),count(*) FILTER(WHERE offered),count(*) FILTER(WHERE accepted)),
    'adjacent',json_array(count(*) FILTER(WHERE submitted_invited),count(*) FILTER(WHERE invite_interview),count(*) FILTER(WHERE interview_offer),count(*) FILTER(WHERE accepted)),
    'sources',(SELECT json_group_array(json_array(name,n,invited,offers)) FROM (
        SELECT source name,count(*) n,sum(invited) invited,sum(offered) offers FROM facts GROUP BY source ORDER BY n DESC,name LIMIT 20)),
    'resumes',(SELECT json_group_array(json_array(name,n,invited,offers)) FROM (
        SELECT resume name,count(*) n,sum(invited) invited,sum(offered) offers FROM facts GROUP BY resume ORDER BY n DESC,name LIMIT 20)),
    'outcomes',(SELECT json_group_array(json_array(outcome,n)) FROM (SELECT outcome,count(*) n FROM facts GROUP BY outcome ORDER BY n DESC,outcome)),
    'trend',(SELECT json_group_array(json_array(month,n,o)) FROM (SELECT * FROM (
        SELECT substr(day,1,7) month,count(*) n,sum(offered) o FROM facts GROUP BY month ORDER BY month DESC LIMIT 24) ORDER BY month)),
    'days',(SELECT json_group_array(json_array(day,n)) FROM (
        SELECT day,count(*) n FROM facts WHERE day>=date((SELECT coalesce(json_extract(v,'$.until'),(SELECT max(day) FROM facts)) FROM f),'-90 days') GROUP BY day ORDER BY day)),
    'waits',(SELECT json_group_array(json_array(bucket,n)) FROM (SELECT bucket,count(*) n,min(wait) w FROM waits GROUP BY bucket ORDER BY w)),
    'flow',(SELECT json_group_array(json_array(src,dest,n)) FROM (SELECT src,dest,count(DISTINCT app) n FROM flows
        WHERE src IS NOT NULL AND src!=dest GROUP BY src,dest ORDER BY n DESC,src,dest LIMIT 12)),
    'stages',(SELECT json_group_array(json_array(name,apps,passed,failed,pending,skipped,average,tm,hours,w,employer)) FROM (
        SELECT name,count(DISTINCT app) apps,count(*) FILTER(WHERE state='passed') passed,count(*) FILTER(WHERE state='failed') failed,
            count(*) FILTER(WHERE state IN ('pending','scheduled')) pending,count(*) FILTER(WHERE state='skipped') skipped,
            avg(minutes) FILTER(WHERE decided AND minutes>0) average,count(*) FILTER(WHERE decided AND minutes>0) tm,
            avg(hours) FILTER(WHERE decided AND hours>=0) hours,count(*) FILTER(WHERE decided AND hours>=0) w,
            count(DISTINCT CASE WHEN state='failed' AND c.status='rejected' THEN app END) employer
        FROM st JOIN cohort c ON c.id=st.app GROUP BY name ORDER BY apps DESC,name LIMIT 30)),
    'paths',(SELECT json_group_array(json_array(prev,name,n,d)) FROM (
        SELECT p.prev,p.name,count(DISTINCT p.app) n,x.d FROM paths p JOIN
            (SELECT name,count(DISTINCT app) d FROM st WHERE state='passed' GROUP BY name) x ON x.name=p.prev
        WHERE p.prev_state='passed' AND p.state IN ('passed','failed') GROUP BY p.prev,p.name ORDER BY n DESC,p.prev,p.name LIMIT 12)),
    'salary',(SELECT json_group_array(json_array(currency,basis,n,amount)) FROM (
        SELECT currency,basis,count(*) n,avg(salary) amount FROM terms GROUP BY currency,basis ORDER BY n DESC,currency,basis LIMIT 20)),
    'ratings',(SELECT json_group_array(json_array(dim,n,score)) FROM (SELECT dim,count(*) n,avg(score) score FROM reviews GROUP BY dim ORDER BY dim)),
    'scatter',(SELECT json_group_array(json_array(preparation,performance,n)) FROM (
        SELECT preparation,performance,count(*) n FROM st WHERE preparation IS NOT NULL AND performance IS NOT NULL GROUP BY preparation,performance ORDER BY preparation,performance)),
    'reasons',(SELECT json_group_array(json_array(name,party,n)) FROM (
        SELECT min(name) name,party,count(DISTINCT app) n FROM reasons GROUP BY party,fold(name) ORDER BY n DESC,party,name LIMIT 12)),
    'questions',(SELECT json_group_array(json_array(name,n)) FROM (SELECT min(name) name,count(*) n FROM questions GROUP BY key ORDER BY n DESC,name LIMIT 12))
) FROM facts
