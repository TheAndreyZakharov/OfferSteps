import { effectiveScope } from './resume-scope'
import { invoke } from '@tauri-apps/api/core'
import { chartTooltip } from './chart-tooltip'
import { calendar, compareOffers, flow, histogram, outcomes, scatter, section, timeline } from './insight-charts'
import { btn, el, number, percent, tr, type Facet, type Filters, type Inspect, type Report, type Summary } from './insight-model'
import './insights.css'

type Member=[number,string,string,string]
type Field=[string,string,string?]
type ReportTab='overview'|'stages'|'signals'
const fields=(): Field[]=>[
  ['company',tr('Компания содержит','Company contains')],['position',tr('Должность содержит','Role contains')],
  ['grade',tr('Грейд','Grade')],['source',tr('Источник','Source')],['resume',tr('Текстовая метка резюме','Résumé text label')],
  ['workMode',tr('Формат работы','Work arrangement')],['location',tr('Местоположение содержит','Location contains')],
  ['stage',tr('Название этапа','Stage name')],['reason',tr('Причина отказа содержит','Reason contains')],
  ['tag',tr('Тег','Tag')],['minRating',tr('Оценка вакансии от','Min vacancy rating'),'rating'],
  ['currency',tr('Валюта вакансии (USD, RUB…)','Advertised currency (USD, EUR…)')],['minSalary',tr('Зарплата от','Salary from'),'number'],
  ['maxSalary',tr('Зарплата до','Salary to'),'number']
]
function field(def:Field){
  const [key,title,type='text']=def, label=el('label',title)
  const input=el('input');input.name=key;input.type=type==='rating'?'number':type;input.autocomplete='off'
  if(input.type==='number'){input.min=type==='rating'?'1':'0';input.max=type==='rating'?'5':'999999999999';input.step='1'}
  if(key==='currency'){input.maxLength=3;input.pattern='[A-Za-z]{3}'}
  label.append(input);return label
}
function empty(box:HTMLElement){box.append(el('p',tr('Пока недостаточно записей.','No matching observations yet.')))}
function grid(...nodes:HTMLElement[]){const g=el('div');g.className='ins-columns';g.append(...nodes);return g}
function sample(n:number){return 'n = '+number(n)}
function ranking(title:string,caption:string,items:{name:string;value:number;facet:Facet}[],inspect:Inspect) {
  const box=section(title,caption)
  if(!items.length){empty(box);return box}
  const max=Math.max(...items.map(r=>r.value),1)
  for(const item of items){
    const b=btn('',()=>inspect(item.name,item.facet));b.className='ins-rank'
    const name=el('span',item.name);name.append(el('i'));name.style.setProperty('--size',item.value/max*100+'%')
    b.append(name,el('strong',number(item.value)));chartTooltip(b,item.name+' · '+number(item.value));box.append(b)
  }
  return box
}
function detailTable(title:string,description:string,cols:string[],rows:{cells:string[];facet:Facet}[],inspect:Inspect){
  const box=section(title,description);if(!rows.length){empty(box);return box}
  const scroll=el('div');scroll.className='ins-table-scroll';scroll.tabIndex=0;scroll.ariaLabel=title
  const t=el('table');const th=t.createTHead().insertRow()
  for(const label of cols){const cell=el('th',label);cell.scope='col';th.append(cell)}
  const body=t.createTBody()
  for(const row of rows){
    const tr=body.insertRow()
    row.cells.forEach((v,i)=>{const td=tr.insertCell();if(i)td.textContent=v;else td.append(btn(v,()=>inspect(v,row.facet)))})
  }
  scroll.append(t);box.append(scroll);return box
}
function mainKpis(s:Summary){
  return [
    {name:tr('Отправлено откликов','Submitted'),val:number(s.submitted),detail:tr('включая архив','including archive'),kind:'cohort'},
    {name:tr('Конверсия в оффер','Offer conversion'),val:percent(s.offers,s.submitted),detail:number(s.offers)+' / '+number(s.submitted),kind:'offers'},
    {name:tr('Медиана ответа','Median response'),val:number(s.replyMedian),detail:tr('дн.','days')+' · '+sample(s.replyN),kind:'reply'},
    {name:tr('До оффера, в среднем','Mean time to offer'),val:number(s.offerMean),detail:tr('дн.','days')+' · '+sample(s.offerN),kind:'offerWait'},
    {name:tr('Среднее время ответа','Mean response'),val:number(s.replyMean),detail:tr('дн.','days')+' · '+sample(s.replyN),kind:'reply'},
    {name:tr('Этапов на вакансию','Stages per application'),val:number(s.meanStages),detail:tr('включая вакансии без этапов','includes applications with zero stages'),kind:'cohort'},
    {name:tr('Проведено интервью','Completed interviews'),val:number(s.completedInterviews),detail:tr('этапы типа «Собеседование»','stages marked as interviews'),kind:'completedInterviews'},
    {name:tr('Среднее интервью','Mean interview length'),val:number(s.interviewMean),detail:tr('мин','min')+' · '+sample(s.interviewN),kind:'interview'},
    {name:tr('Время на интервью','Total interview time'),val:number(s.interviewSum),detail:tr('мин','min')+' · '+sample(s.interviewN),kind:'interview'}
  ]
}
function overview(data:Report,filters:Filters,inspect:Inspect){
  const wrap=el('div'),cards=el('div');cards.className='ins-kpis'
  for(const item of mainKpis(data.summary)){
    const card=btn('',()=>inspect(item.name,{kind:item.kind}));card.disabled=item.val==='—'
    card.append(el('span',item.name),el('strong',item.val),el('small',item.detail));chartTooltip(card,item.name+' · '+item.val+'\n'+item.detail);cards.append(card)
  }
  const steps=[['cohort',tr('Отклики','Submitted')],['invited',tr('Приглашения','Invited')],['interviewed',tr('Интервью пройдены','Interviewed')],['offers',tr('Офферы','Offers')],['accepted',tr('Принятые офферы','Accepted')]]
  const funnel=detailTable(tr('Воронка выборки','Filtered funnel'),tr('Каждая вакансия учитывается один раз на этапе. Пропущенные статусы не подразумеваются.','Each application counts once per milestone. Skipped statuses are not inferred.'),
    [tr('Этап','Milestone'),tr('Вакансии','Applications'),tr('От откликов','Of submissions'),tr('От предыдущего','Of previous')],
    steps.map(([kind,title],i)=>({cells:[title,number(data.milestones[i]),percent(data.milestones[i],data.summary.submitted),i?percent(data.adjacent[i-1],data.milestones[i-1]):'—'],facet:{kind}})),inspect)
  wrap.append(cards,funnel,grid(timeline(data,inspect),outcomes(data,inspect),histogram(data,inspect),calendar(data,filters,inspect)))
  return wrap
}
function stageAnalysis(r:Report,inspect:Inspect){
  const wrap=el('div')
  const names=[tr('Этап','Stage'),tr('Вакансии','Applications'),tr('Доля когорты','Cohort share'),tr('Пройдено / решено','Passed / decided'),
    tr('Не пройдено / решено','Failed / decided'),tr('В ожидании','Pending'),tr('Пропущено','Skipped'),
    tr('Отказ работодателя¹','Employer rejection¹'),tr('Длительность, мин','Length, min'),tr('Ответ, ч','Feedback, h')]
  const measure=(average:number|null,n:number)=>average===null?'—':number(average)+' ('+sample(n)+')'
  const stages=detailTable(tr('Этапы отбора','Selection stages'),
    tr('До 30 частых названий. В процентах прохождения только завершённые этапы. ¹ Доля вакансий с проваленным этапом и текущим отказом работодателя, не доказательство причины.',
    'Up to 30 frequent stage names. Pass/fail rates use decided stage entries only. ¹ Share of these applications with a failed stage and a current employer rejection, not a causal attribution.'),
    names,r.stages.map(([name,apps,passed,failed,pending,skipped,minutes,tm,hours,w,rejected])=>({
      cells:[name,number(apps),percent(apps,r.summary.submitted),passed+' / '+(passed+failed)+' · '+percent(passed,passed+failed),
        failed+' / '+(passed+failed)+' · '+percent(failed,passed+failed),number(pending),number(skipped),percent(rejected,apps),measure(minutes,tm),measure(hours,w)],facet:{kind:'stage',key:name}})),inspect)
  const path=detailTable(tr('Последовательные этапы','Adjacent stages'),
    tr('Число вакансий с пройденным первым и завершённым следующим этапом из всех вакансий, прошедших первый. Пропущенные этапы исключены. Показаны до 12 пар.',
      'Applications that passed the first stage and finished the next, out of all who passed the first. Skipped stages are omitted. Up to 12 pairs.'),
    [tr('Переход','Path'),tr('Процессы','Applications'),tr('Конверсия','Conversion')],
    r.paths.map(([a,b,n,d])=>({cells:[a+' → '+b,n+' / '+d,percent(n,d)],facet:{kind:'path',key:a,extra:b}})),inspect)
  const note=section(tr('Гипотезы для проверки','Questions to investigate'),
    tr('Это наблюдения, не диагноз. Молчание работодателя не доказывает отказ ATS.','These are observations, not a diagnosis. Silence is not evidence of an ATS rejection.'))
  const candidates=r.stages.filter(s=>s[2]+s[3]>=5&&s[3]>=3&&s[3]>=s[2]).sort((a,b)=>b[3]/(b[2]+b[3])-a[3]/(a[2]+a[3])).slice(0,3)
  if(!candidates.length)note.append(el('p',tr('Нет этапа с 5+ решениями и не менее 3 неудач, составляющих половину или больше.','No stage has 5+ decisions and at least 3 failures accounting for half or more.')))
  for(const [name,,passed,failed] of candidates){
    const line=el('p');line.append(btn(name,()=>inspect(name,{kind:'stage',key:name})),
      ' · '+failed+'/'+(passed+failed)+tr(' не пройдено. Сравните требования, свои заметки и обратную связь.',' failed. Compare requirements, notes and feedback before drawing conclusions.'));note.append(line)
  }
  wrap.append(stages,grid(path,note),flow(r,inspect));return wrap
}
function signals(r:Report,inspect:Inspect){
  const party:Record<string,string>={employer:tr('Работодатель','Employer'),candidate:tr('Кандидат','Candidate'),stage:tr('Этап','Stage')}
  const dimensions:Record<string,string>={vacancy:tr('Вакансия','Vacancy'),company:tr('Компания','Company'),offer:tr('Оффер','Offer'),
    interview:tr('Собеседование','Interview'),preparation:tr('Подготовка','Preparation'),performance:tr('Выступление','Performance')}
  const comparison=(dim:'source'|'resume',rows:Report['sources'])=>detailTable(dim==='source'?tr('Источники','Sources'):tr('Текстовые метки резюме','Résumé text labels'),
    tr('До 20 групп в текущей выборке. Пустое значение — отдельная группа.','Up to 20 groups in this cohort. Missing values form their own group.'),
    [tr('Группа','Group'),tr('Отклики','Submitted'),tr('Приглашения','Invited'),tr('Офферы','Offers'),tr('В оффер','Offer rate')],
    rows.map(([key,n,i,o])=>({cells:[key||tr('Не указано','Not specified'),number(n),number(i),number(o),percent(o,n)],facet:{kind:dim,key}})),inspect)
  return grid(comparison('source',r.sources),comparison('resume',r.resumes),
    ranking(tr('Причины отказа','Recorded reasons'),tr('До 12 частых причин. Число разных вакансий в каждой категории.','Up to 12 frequent reasons. Distinct applications per category.'),
      r.reasons.map(([key,p,value])=>({name:party[p]+' · '+key,value,facet:{kind:'reason',key,extra:p}})),inspect),
    ranking(tr('Вопросы на интервью','Interview questions'),tr('Только завершённые этапы типа «Собеседование». Один вопрос на строку, без повторов внутри интервью. До 12 вопросов.','Completed interview stages only. One question per line, counted once per interview. Up to 12 frequent questions.'),
      r.questions.map(([key,value])=>({name:key,value,facet:{kind:'question',key}})),inspect),
    detailTable(tr('Средние предложения','Mean offer pay'),tr('Только фактическая месячная сумма, известная валюта и тип суммы. До 20 групп, без пересчёта валют.','Actual monthly pay only, with explicit currency and tax basis. Up to 20 groups; no currency conversion.'),
      [tr('Валюта и база','Currency & basis'),tr('Среднее','Mean'),tr('Офферы','Offers')],r.salary.map(([c,b,n,a])=>({cells:[c+' · '+(b==='gross'?tr('до налогов','gross'):tr('на руки','net')),number(a),number(n)],facet:{kind:'salary',key:c,extra:b}})),inspect),
    detailTable(tr('Личные оценки','Personal ratings'),tr('Пропуски не считаются нулями. Оценка компании взвешена по вакансиям.','Missing scores are excluded. Company scores are weighted by application.'),
      [tr('Показатель','Dimension'),tr('Среднее из 5','Mean / 5'),'n'],r.ratings.map(([key,n,a])=>({cells:[dimensions[key]||key,number(a),number(n)],facet:{kind:'rating',key}})),inspect),
    scatter(r,inspect)
  )
}
export function insights(open:(id:number)=>Promise<void>):HTMLElement {
  const reportScope=effectiveScope('analytics') // snapshot shared by every chart and its drilldowns
  const root=el('div');root.className='insights'
  root.append(el('h2',tr('Исследование откликов','Application insights')),el('p',tr('Изучите, где меняется результат и сколько длится отбор. Выберите показатель, чтобы открыть записи, из которых он рассчитан.',
    'See where outcomes change and how long hiring takes. Select a metric to explore the applications behind it.')))
  const form=el('form');form.className='ins-filter'
  const period=el('div');period.className='ins-controls';period.append(field(['from',tr('Дата отклика с','Submitted from'),'date']),field(['until',tr('Дата отклика по','Submitted through'),'date']))
  const options=el('details'),fieldsWrap=el('div');fieldsWrap.className='ins-fields'
  options.append(el('summary',tr('Дополнительные фильтры','More filters')),fieldsWrap)
  for(const f of fields())fieldsWrap.append(field(f))
  const actions=el('div');actions.className='ins-actions'
  const apply=el('button',tr('Применить','Apply filters'));apply.type='submit';apply.className='primary'
  const reset=btn(tr('Сбросить','Reset'),()=>{form.reset();baseline=null;void load({})})
  const pin=btn(tr('Запомнить для сравнения','Pin for comparison'),()=>{
    if(!data||dirty)return;baseline={...current};baseReport=data;draw()
  })
  const previous=btn(tr('Сравнить с прошлым периодом','Compare previous period'),()=>{
    const f=read();if(!f)return
    if(!f.from||!f.until){hint.textContent=tr('Выберите обе границы периода.','Choose both date bounds.');return}
    const day=86400000,a=Date.parse(String(f.from)+'T12:00:00Z'),b=Date.parse(String(f.until)+'T12:00:00Z')
    const iso=(v:number)=>new Date(v).toISOString().slice(0,10)
    baseline={...f,from:iso(a-(b-a+day)),until:iso(a-day)};void load(f)
  })
  actions.append(apply,reset,pin,previous)
  const hint=el('p');hint.setAttribute('role','status')
  form.append(period,options,actions,hint)
  const results=el('div');results.className='ins-results';root.append(form,results)
  let current:Filters={},baseline:Filters|null=null,baseReport:Report|null=null,data:Report|null=null,tab:ReportTab='overview',revision=0,dirty=false
  const read=():Filters|null=>{
    if(!form.reportValidity())return null
    const f:Filters={};for(const [k,raw] of new FormData(form)){
      const v=String(raw).trim();if(v)f[k]=['minRating','minSalary','maxSalary'].includes(k)?Number(v):v
    }
    let message=''
    if(f.from&&f.until&&f.from>f.until)message=tr('Начало периода позже окончания.','Start date must not follow the end date.')
    else if((f.minSalary!==undefined||f.maxSalary!==undefined)&&!f.currency)message=tr('Для зарплатного диапазона укажите валюту вакансии.','Set the advertised currency for a salary range.')
    else if(f.minSalary!==undefined&&f.maxSalary!==undefined&&f.minSalary>f.maxSalary)message=tr('Минимальная зарплата больше максимальной.','Minimum salary exceeds the maximum.')
    if(message){hint.textContent=message;return null}
    return f
  }
  form.oninput=()=>{dirty=true;pin.disabled=true;hint.textContent=tr('Фильтры изменены. Примените их, чтобы обновить результат.','Filters changed. Apply to update the displayed report.')}
  form.onsubmit=e=>{e.preventDefault();const f=read();if(f)void load(f)}
  function inspect(label:string,facet:Facet,scope:Filters=current){
    const dialog=el('dialog');dialog.className='ins-dialog'
    const heading=el('h2',label);dialog.setAttribute('aria-label',label)
    const close=btn(tr('Закрыть','Close'),()=>dialog.close()),rows=el('div'),status=el('p'),filters={...scope}
    rows.className='ins-members';status.setAttribute('role','status')
    let offset=0,request=0;const more=btn(tr('Показать ещё','Show more'),()=>void fetch())
    const fetch=async()=>{
      const token=++request;more.disabled=true;status.textContent=tr('Загрузка…','Loading…')
      try{
        const items=await invoke<Member[]>('insight_members',{scope:reportScope,filter:filters,facet,offset})
        if(token!==request||!dialog.open)return
        for(const [id,company,role,date] of items.slice(0,30)){
          const b=btn('',()=>{dialog.close();void open(id)});b.append(el('strong',company),el('span',role+' · '+date));rows.append(b)
        }
        offset+=Math.min(30,items.length);status.textContent=offset?tr('Показано: ','Shown: ')+offset:tr('Нет подходящих вакансий.','No matching applications.')
        more.hidden=items.length<=30;more.textContent=tr('Показать ещё','Show more')
      }catch{if(token===request&&dialog.open){status.textContent=tr('Не удалось загрузить вакансии.','Applications could not be loaded.');more.textContent=tr('Повторить','Retry')}}
      finally{if(token===request)more.disabled=false}
    }
    const head=el('header');head.append(heading,close);dialog.append(head,rows,status,more);root.append(dialog)
    dialog.addEventListener('close',()=>{request++;dialog.remove()},{once:true});dialog.showModal();void fetch()
  }
  function draw(){
    if(!data)return
    results.replaceChildren();pin.disabled=dirty
    if(baseline){
      const compare=section(tr('Сравнение выборок','Cohort comparison'),tr('A — закреплённая выборка. B — текущая. При пересечении условий одна вакансия может входить в обе.','A is the pinned cohort; B is the current one. Overlapping filters can include the same application in both.'))
      const names=Object.fromEntries([['from',tr('с','from')],['until',tr('по','through')],...fields().map(([k,l])=>[k,l])])
      const fmt=(f:Filters)=>Object.entries(f).map(([k,v])=>names[k]+': '+v).join(' · ')||tr('Все отклики','All submissions')
      compare.append(el('p','A · '+fmt(baseline)),el('p','B · '+fmt(current)),btn(tr('Убрать сравнение','Remove comparison'),()=>{baseline=baseReport=null;draw()}))
      if(baseReport){
        compare.append(el('h4',tr('Конверсия в оффер','Offer conversion')),compareOffers(baseReport,data,side=>inspect(side+' · '+tr('Офферы','Offers'),{kind:'offers'},side==='A'?baseline!:current)))
        const table=el('table'),head=table.createTHead().insertRow();for(const s of [tr('Показатель','Metric'),'A','B'])head.append(el('th',s))
        const body=table.createTBody(),a=mainKpis(baseReport.summary),b=mainKpis(data.summary)
        a.forEach((v,i)=>{const row=body.insertRow();for(const text of [v.name,v.val+' · '+v.detail,b[i].val+' · '+b[i].detail])row.insertCell().textContent=text});compare.append(table)
      }else compare.append(el('p',tr('Измените период, фильтр или стратегию и нажмите «Применить».','Change a period, filter or strategy and apply it.')))
      results.append(compare)
    }
    if(!data.summary.submitted){
      const blank=section(tr('Нет откликов в выборке','No submissions in this cohort'),tr('Укажите дату отклика в карточке или измените фильтры. Вакансии без отклика доступны в обзоре за всё время.','Set a submission date on a card or change the filters. Unsubmitted cards remain in the all-time overview.'))
      results.append(blank);return
    }
    const tabs=el('div');tabs.className='ins-tabs';tabs.setAttribute('role','group');tabs.ariaLabel=tr('Раздел отчёта','Report section')
    const content=el('div')
    const choices:[ReportTab,string][]=[['overview',tr('Показатели','Overview')],['stages',tr('Этапы','Stages')],['signals',tr('Вопросы и оценки','Questions & ratings')]]
    for(const [k,label] of choices){
      const b=btn(label,()=>{tab=k;render()});b.dataset.tab=k;tabs.append(b)
    }
    const render=()=>{
      for(const b of tabs.querySelectorAll('button'))b.ariaPressed=String(b.dataset.tab===tab)
      content.replaceChildren(tab==='overview'?overview(data!,current,inspect):tab==='stages'?stageAnalysis(data!,inspect):signals(data!,inspect))
    }
    render();results.append(tabs,content)
  }
  async function load(f:Filters){
    const seq=++revision;const reference=baseline&&{...baseline}
    dirty=false;pin.disabled=true;data=null;baseReport=null;current={...f}
    hint.textContent=tr('Расчёт…','Calculating…');results.replaceChildren();results.ariaBusy='true'
    try{
      const [r,b]=await Promise.all([invoke<Report>('insights',{scope:reportScope,filter:f}),reference?invoke<Report>('insights',{scope:reportScope,filter:reference}):Promise.resolve(null)])
      if(seq!==revision)return
      data=r;baseReport=b;if(!dirty)hint.textContent='';draw()
    }catch{if(seq===revision){hint.textContent=tr('Не удалось рассчитать отчёт.','The report could not be calculated.');results.replaceChildren(btn(tr('Повторить','Retry'),()=>void load(f)))}}
    finally{if(seq===revision)results.ariaBusy='false'}
  }
  void load({})
  return root
}
