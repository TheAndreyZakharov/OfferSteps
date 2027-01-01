import {invoke} from '@tauri-apps/api/core'
import { btn, el, number, tr } from './insight-model'
import {catalogAvailable,scopeFromKey,scopeKey,scopeLabel,scopeOptions,type ResumeScope} from './resume-scope'
import {milestoneAxes,monthFilter,monthlyAxes,overlaps,type CohortFilter,type CohortReport,type Datum,type Series} from './resume-comparison-model'
import {comparePlot,compareTable,symbols} from './resume-comparison-plot'
import './resume-comparison.css'

type Member={id:number;company:string;position:string;applied:string}
const noResponse=tr('Без ответа (статус)','No response (status)')
function pick(label:string,choices:[string,string][]){
  const wrap=el('label',label),select=el('select')
  for(const [k,v] of choices)select.add(new Option(v,k));wrap.append(select)
  return {wrap,select}
}

// Choices are local to this analytics view. Never rewrite the global résumé or page override.
export function resumeComparison(names:string[],open:(id:number)=>Promise<void>){
  const root=el('details');root.className='resume-compare';root.hidden=true
  const summary=el('summary',tr('Сравнить резюме','Compare résumés'))
  const description=el('p',tr('Основная выборка берётся со страницы. Добавьте до двух ролей или версий. Даты, источник и текстовая метка одинаковы для всех выборок.',
    'Start with the page selection and add up to two roles or versions. All cohorts use the same submission dates, source and résumé text label.'))
  const picker=pick(tr('Добавить к сравнению','Add to comparison'),[])
  const add=btn(tr('Добавить','Add'),()=>{
    const s=scopeFromKey(picker.select.value),idx=picks.findIndex(x=>x===null)
    if(!s||!primary||idx<0||[primary.scope,...picks].some(other=>other&&scopeKey(other)===scopeKey(s)))return
    picks[idx]=s;shown.add(idx+1);renderPicker();void fetchReports()
  })
  const tools=el('div');tools.className='resume-compare-picker';tools.append(picker.wrap,add)
  const selected=el('div');selected.className='resume-compare-chips'
  const note=el('p');note.className='resume-compare-note'
  const hint=el('p');hint.setAttribute('role','status')
  const content=el('div'),legend=el('div'),chart=el('div')
  legend.className='resume-compare-legend';legend.setAttribute('role','group');legend.ariaLabel=tr('Ряды графика','Chart series')
  const dimension=pick(tr('Сравнить','Compare'),[['milestones',tr('Этапы воронки','Funnel milestones')],['months',tr('Офферы по месяцу отклика','Offers by submission month')]])
  const units=pick(tr('Шкала графика','Chart scale'),[['share',tr('Доля откликов','Share of submissions')],['count',tr('Количество','Count')]])
  const options=el('div');options.className='resume-compare-controls';options.append(dimension.wrap,units.wrap)
  const caption=el('p')
  content.append(options,legend,caption,chart);content.hidden=true
  root.append(summary,description,tools,selected,note,hint,content)
  let primary:Series|null=null,filter:CohortFilter|null=null,series:Series[]=[],revision=0
  const picks:(ResumeScope|null)[]=[null,null],shown=new Set([0,1,2])
  let cache=new Map<string,Promise<CohortReport>>(),dialog:HTMLDialogElement|null=null
  const reset=()=>{picks.fill(null);shown.clear();[0,1,2].forEach(i=>shown.add(i));root.open=false;dimension.select.value='milestones';units.select.value='share'}
  const pause=()=>{revision++;cache=new Map();primary=null;series=[];filter=null;dialog?.close();root.hidden=true;content.hidden=true;chart.replaceChildren()}
  window.addEventListener('offersteps-imported',e=>{if((e as CustomEvent).detail?.replaced){reset();pause()}})
  const update=(f:CohortFilter,scope:ResumeScope,report:CohortReport)=>{
    pause();primary={scope,slot:0,report};filter={...f};root.hidden=false
    // Suppress a duplicate if a former comparison becomes the page's new primary.
    for(let i=0;i<picks.length;i++)if(picks[i]&&scopeKey(picks[i]!)===scopeKey(scope))picks[i]=null
    renderPicker();void fetchReports()
  }
  function renderPicker(){
    if(!primary)return
    const blocked=new Set([scopeKey(primary.scope),...picks.filter(s=>s!==null).map(scopeKey)])
    scopeOptions(picker.select)
    for(const opt of Array.from(picker.select.options))if(blocked.has(opt.value))opt.remove()
    const first=picker.select.options.item(0)
    if(first)picker.select.value=first.value
    add.disabled=picker.select.disabled=!first||!picks.includes(null)||!catalogAvailable()
    selected.replaceChildren()
    const tag=el('span',tr('Основная: ','Primary: ')+scopeLabel(primary.scope));tag.className='resume-primary-tag';selected.append(tag)
    for(const [idx,s] of picks.entries())if(s){
      const b=btn(scopeLabel(s)+' ×',()=>{picks[idx]=null;renderPicker();void fetchReports();if(!add.disabled)add.focus()})
      b.ariaLabel=tr('Убрать из сравнения: ','Remove from comparison: ')+scopeLabel(s);selected.append(b)
    }
    const scopes=[primary.scope,...picks.filter(s=>s!==null)]
    const overlap=scopes.some((a,i)=>scopes.slice(i+1).some(b=>overlaps(a,b)))
    note.hidden=!overlap
    note.textContent=overlap?tr('Выборки пересекаются: общий итог включает свои подгруппы. Сравнивайте столбцы, но не суммируйте их.',
      'These cohorts overlap: a total includes its subgroups. Compare the columns; do not add them together.'):''
  }
  async function fetchReports(){
    const n=++revision
    if(!primary||!filter)return
    dialog?.close();content.hidden=true;hint.replaceChildren()
    if(!picks.some(Boolean)){
      if(!catalogAvailable())hint.textContent=tr('Каталог резюме недоступен.','Résumé catalog unavailable.')
      return
    }
    const f=filter,p=primary
    hint.textContent=tr('Расчёт выборок…','Calculating cohorts…')
    const tasks=picks.map(async(s,idx):Promise<Series|null>=>{
      if(!s)return null
      const key=scopeKey(s)
      let req=cache.get(key)
      if(!req){req=invoke<CohortReport>('funnel',{scope:s,filter:f,asOf:p.report.progress?.as_of});cache.set(key,req)}
      return {scope:s,slot:idx+1,report:await req}
    })
    try{
      const extra=await Promise.all(tasks);if(n!==revision)return
      series=[p,...extra.filter(s=>s!==null)]
      const small=series.filter(s=>s.report.counts[0]>0&&s.report.counts[0]<5)
      hint.textContent=small.length?tr('Малая выборка (n < 5): ','Small sample (n < 5): ')+small.map(s=>scopeLabel(s.scope)).join('; ')+'. '+tr('Сравнивайте числа, не делайте вывод о лучшей версии.','Compare the counts, not a ranking of résumés.'):''
      content.hidden=false;drawLegend();drawChart()
    }catch{
      if(n!==revision)return
      hint.replaceChildren(tr('Сравнение не рассчитано. ','Comparison unavailable. '),btn(tr('Повторить','Retry'),()=>{cache.clear();void fetchReports()}))
    }
  }
  function drawLegend(){
    legend.replaceChildren()
    for(const s of series){
      const b=btn('',()=>{if(shown.has(s.slot))shown.delete(s.slot);else shown.add(s.slot);b.ariaPressed=String(shown.has(s.slot));drawChart()})
      b.ariaPressed=String(shown.has(s.slot));b.dataset.series=String(s.slot)
      const symbol=el('i',symbols[s.slot]);symbol.ariaHidden='true';b.append(symbol,scopeLabel(s.scope)+' · n = '+number(s.report.counts[0]))
      legend.append(b)
    }
  }
  function drawChart(){
    if(!filter||!series.length)return
    const monthly=dimension.select.value==='months',rate=units.select.value==='share'
    const axes=monthly?monthlyAxes(series,filter):milestoneAxes(series,names)
    caption.textContent=monthly
      ?tr('До 24 общих календарных месяцев. Оффер относится к месяцу отклика. Пробел означает, что откликов не было и доля не определена.',
        'Up to 24 shared calendar months. Offers belong to the original submission month. A gap in the share chart means no submissions, so the rate is undefined.')
      :tr('Доля каждого этапа от всех откликов своей выборки. Пропущенный этап не засчитывается. Нажмите на маркер или число, чтобы увидеть вакансии.',
        'Each milestone is a share of its own cohort’s submissions. Skipped stages are not inferred. Select a marker or a count to see the applications.')
    const tabAxes=monthly?axes:milestoneAxes(series,[...names,noResponse])
    chart.replaceChildren(comparePlot(axes,series,shown,rate,inspect),compareTable(tabAxes,series,inspect,monthly))
  }
  dimension.select.onchange=units.select.onchange=drawChart
  function inspect(s:Series,d:Datum,label:string){
    if(!filter||!d.count)return
    dialog?.close()
    const f=monthFilter(filter,d.month),modal=el('dialog');dialog=modal;modal.className='ins-dialog resume-drill'
    const title=scopeLabel(s.scope)+' · '+label
    const head=el('header'),heading=el('h2',title);modal.ariaLabel=title
    head.append(heading,btn(tr('Закрыть','Close'),()=>modal.close()))
    const list=el('div'),status=el('p');list.className='ins-members';status.setAttribute('role','status')
    let offset=0,pending=false
    const more=btn(tr('Показать ещё','Show more'),()=>void fetch())
    async function fetch(){
      if(pending)return;pending=true;more.disabled=true;status.textContent=tr('Загрузка…','Loading…')
      try{
        const rows=await invoke<Member[]>('funnel_members',{scope:s.scope,filter:f,step:d.step,offset})
        if(!modal.open)return
        for(const r of rows){
          const b=btn('',()=>{modal.close();void open(r.id)})
          b.append(el('b',r.company),el('span',r.position+' · '+r.applied));list.append(b)
        }
        offset+=rows.length;more.hidden=offset>=d.count||!rows.length;more.textContent=tr('Показать ещё','Show more')
        status.textContent=tr('Показано: ','Shown: ')+number(offset)+' / '+number(d.count)
      }catch{if(modal.open){status.textContent=tr('Не удалось загрузить вакансии.','Applications could not be loaded.');more.textContent=tr('Повторить','Retry')}}
      finally{pending=false;more.disabled=false}
    }
    modal.append(head,list,status,more);modal.onclose=()=>{if(dialog===modal)dialog=null;modal.remove()}
    root.append(modal);modal.showModal();void fetch()
  }
  return {root,update,pause,reset}
}
