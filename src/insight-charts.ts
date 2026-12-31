import { language } from './locale'
import { chartTooltip } from './chart-tooltip'
import { btn, dateName, el, number, percent, statusName, tr, type Facet, type Inspect, type Report, type Filters } from './insight-model'

type Entry = { label:string; value:number; facet:Facet }
const ns='http://www.w3.org/2000/svg'
function svgNode(tag:string,attrs:Record<string,string|number>={}) {
  const n=document.createElementNS(ns,tag)
  for(const [key,val] of Object.entries(attrs))n.setAttribute(key,String(val))
  return n
}
function plot(width:number,height:number,title:string){
  const svg=svgNode('svg',{viewBox:'0 0 '+width+' '+height,role:'group','aria-label':title})
  svg.classList.add('ins-plot')
  return svg
}
function clickMark(mark:SVGElement,label:string,run:()=>void){
  chartTooltip(mark,label)
  mark.setAttribute('role','button');mark.setAttribute('tabindex','0');mark.setAttribute('aria-label',label)
  mark.addEventListener('click',run)
  mark.addEventListener('keydown',e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();run()}})
}
function text(svg:SVGElement,x:number,y:number,value:string,anchor='start'){
  const t=svgNode('text',{x,y,'text-anchor':anchor});t.textContent=value;svg.append(t)
}
function dataRows(entries:Entry[],inspect:Inspect){
  const list=el('div');list.className='ins-data'
  for(const e of entries){
    const b=btn('',()=>inspect(e.label,e.facet))
    b.disabled=!e.value
    b.append(el('span',e.label),el('strong',number(e.value)));list.append(b)
  }
  return list
}
export function section(title:string,description:string){
  const box=el('article');box.className='ins-chart'
  box.append(el('h3',title),el('p',description))
  return box
}
function empty(){return el('p',tr('Пока нет подходящих записей.','No matching observations yet.'))}
function withTable(svg:SVGElement,entries:Entry[],inspect:Inspect,caption?:string){
  const box=el('div'),viewport=el('div');viewport.className='ins-svg-scroll';viewport.append(svg);box.append(viewport)
  if(svg.classList.contains('ins-flow')){viewport.tabIndex=0;viewport.ariaLabel=svg.getAttribute('aria-label')}
  if(caption)box.append(el('small',caption))
  const details=el('details');details.append(el('summary',tr('Значения графика','Chart values')),dataRows(entries,inspect));box.append(details)
  return box
}

function legendItem(label:string,color:string) {
  const item=el('span');item.className='ins-legend-item'
  const swatch=el('i');swatch.className='ins-swatch';swatch.style.setProperty('--swatch',color);swatch.ariaHidden='true'
  item.append(swatch,el('span',label));return item
}
function axisStep(max:number) {
  const magnitude=10**Math.floor(Math.log10(Math.max(1,max/3)))
  return Math.max(1,([1,2,5,10].find(n=>n*magnitude>=max/3)||10)*magnitude)
}
export function timeline(report:Report,inspect:Inspect){
  const title=tr('Динамика откликов','Submission trend')
  const box=section(title,tr('До 24 календарных месяцев до последнего отклика включительно. Офферы относятся к месяцу исходного отклика.',
    'Up to the latest 24 calendar months ending with the latest submission. Offers are attributed to the original submission month.'))
  if(!report.trend.length){box.append(empty());return box}
  const map=new Map(report.trend.map(([m,n,o])=>[m,[n,o]]))
  const last=report.trend[report.trend.length-1][0]
  const end=new Date(last+'-01T12:00:00Z'),start=new Date(report.trend[0][0]+'-01T12:00:00Z')
  const floor=new Date(end);floor.setUTCMonth(floor.getUTCMonth()-23)
  if(start<floor)start.setTime(floor.getTime())
  const months:string[]=[]
  while(start<=end){months.push(start.toISOString().slice(0,7));start.setUTCMonth(start.getUTCMonth()+1)}
  const width=360,height=158,svg=plot(width,height,title)
  svg.classList.add('ins-trend')
  const max=Math.max(1,...months.map(m=>map.get(m)?.[0]||0))
  const tickStep=axisStep(max),tickCount=Math.ceil(max/tickStep),top=tickCount*tickStep
  const x=(i:number)=>months.length===1?200:52+(width-70)*i/(months.length-1)
  const y=(v:number)=>124-100*v/top
  const marks=Array.from({length:tickCount+1},(_,i)=>i*tickStep)
  for(const tick of marks){
    const line=svgNode('line',{x1:48,x2:344,y1:y(tick),y2:y(tick),class:'ins-gridline'})
    svg.append(line);text(svg,44,y(tick)+4,number(tick),'end')
  }
  const entries:Entry[]=[],colors=['var(--accent)','var(--muted)'],labels=[tr('Отклики','Submissions'),tr('Офферы','Offers')]
  for(const k of [0,1]){
    const points=months.map((m,i)=>x(i)+','+y(map.get(m)?.[k]||0)).join(' ')
    svg.append(svgNode('polyline',{points,fill:'none',stroke:colors[k],'stroke-width':2,'stroke-linejoin':'round',
      ...(k?{'stroke-dasharray':'4 3'}:{})}))
  }
  // When both series share a coordinate, an outer submissions ring and an
  // inner offer dot remain independently selectable.
  for(const k of [0,1]){
    months.forEach((m,i)=>{
      const [submissions,offers]=map.get(m)||[0,0],val=k?offers:submissions,coincident=submissions===offers
      const mark=svgNode('circle',{cx:x(i),cy:y(val),r:coincident?(k?2.7:5):3.7,fill:coincident&&!k?'none':colors[k],
        ...(coincident&&!k?{stroke:colors[k],'stroke-width':1.8,'pointer-events':'visibleStroke'}:{})})
      const label=dateName(m,true)+' · '+labels[k],facet={kind:k?'monthOffers':'month',key:m}
      if(val)clickMark(mark,label+' · '+number(val),()=>inspect(label,facet))
      else chartTooltip(mark,label+' · 0')
      svg.append(mark);entries.push({label,value:val,facet})
    })
  }
  const labelMonth=(i:number,anchor='middle')=>text(svg,x(i),144,dateName(months[i],true),anchor)
  if(months.length===1)labelMonth(0)
  else{
    labelMonth(0,'start')
    if(months.length>=5)labelMonth(Math.floor((months.length-1)/2))
    labelMonth(months.length-1,'end')
  }
  const legend=el('div');legend.className='ins-legend ins-trend-key'
  labels.forEach((label,k)=>legend.append(legendItem(label,colors[k])))
  box.append(legend,withTable(svg,entries,inspect));return box
}

const outcomeColors:Record<string,string>={
  open:'var(--accent)',accepted:'var(--ins-accepted)',rejected:'var(--ins-rejected)',withdrawn:'var(--ins-withdrawn)',
  silent:'var(--ins-silent)',closed:'var(--ins-closed)',archived:'var(--ins-archived)'
}
function outcomeName(key:string) {
  return key==='withdrawn'?tr('Отказ кандидата / от оффера','Candidate withdrawal / offer decline'):statusName(key)
}
export function outcomes(report:Report,inspect:Inspect){
  const title=tr('Итоги процессов','Process outcomes')
  const box=section(title,tr('Текущий исход каждой вакансии: категории не пересекаются.','One current outcome per application. Categories do not overlap.'))
  const total=report.summary.submitted
  if(!total){box.append(empty());return box}
  const svg=plot(160,120,title);svg.classList.add('ins-donut')
  const counts=new Map(report.outcomes),radius=42,cx=80,cy=60
  const key=el('div');key.className='ins-outcome-key'
  let at=0
  for(const [kind,color] of Object.entries(outcomeColors)){
    const count=counts.get(kind)||0;if(!count)continue
    const length=count/total*2*Math.PI,angle=at-Math.PI/2
    const start=[cx+radius*Math.cos(angle),cy+radius*Math.sin(angle)]
    const end=[cx+radius*Math.cos(angle+length),cy+radius*Math.sin(angle+length)]
    const mark=count===total?svgNode('circle',{cx,cy,r:radius}):
      svgNode('path',{d:'M '+start.join(' ')+' A '+radius+' '+radius+' 0 '+(length>Math.PI?1:0)+' 1 '+end.join(' ')})
    mark.setAttribute('fill','none');mark.setAttribute('stroke',color);mark.setAttribute('stroke-width','11')
    mark.setAttribute('pointer-events','visibleStroke')
    mark.setAttribute('data-outcome',kind);at+=length
    const label=outcomeName(kind),share=percent(count,total),facet={kind:'outcome',key:kind}
    clickMark(mark,label+' · '+number(count)+' · '+share,()=>inspect(label,facet));svg.append(mark)
    const row=btn('',()=>inspect(label,facet));row.dataset.outcome=kind
    row.append(legendItem(label,color),el('strong',number(count)),el('span',share));chartTooltip(row,label+' · '+number(count)+' · '+share);key.append(row)
  }
  text(svg,80,61,number(total),'middle')
  text(svg,80,76,tr('Всего','Total'),'middle')
  box.append(svg,key);return box
}

export function histogram(report:Report,inspect:Inspect){
  const title=tr('Распределение времени ответа','Response-time distribution')
  const box=section(title,tr('Календарные дни до первого зафиксированного ответа. Без ответа в расчёт не входит.','Calendar days until a recorded response; unresolved waits are excluded.'))
  if(!report.waits.length){box.append(empty());return box}
  const svg=plot(320,120,title),entries:Entry[]=[]
  const bins=['0','1-3','4-7','8-14','15+'],map=new Map(report.waits),max=Math.max(...map.values(),1)
  bins.forEach((b,i)=>{
    const val=map.get(b)||0,h=val/max*67,mark=svgNode('rect',{x:12+i*61,y:88-h,width:43,height:Math.max(1,h),rx:3,fill:val?'var(--accent)':'var(--line)'})
    const label=b+' '+tr('дн.','days'),facet={kind:'bucket',key:b}
    if(val){clickMark(mark,label+' · '+number(val),()=>inspect(label,facet)); entries.push({label,value:val,facet})}
    else chartTooltip(mark,label+' · 0')
    svg.append(mark);text(svg,33+i*61,109,b.replaceAll('-','–'),'middle');text(svg,33+i*61,80-h,number(val),'middle')
  })
  box.append(withTable(svg,entries,inspect));return box
}

export function calendar(report:Report,filters:Filters,inspect:Inspect){
  const title=tr('Календарь откликов','Submission calendar')
  const box=section(title,tr('До 13 недель в пределах выбранного периода. Более насыщенный синий означает больше откликов.',
    'Up to 13 weeks within the selected period. Stronger blue indicates more submissions.'))
  const endDay=typeof filters.until==='string'?filters.until:report.days.at(-1)?.[0]
  if(!endDay){box.append(empty());return box}
  const end=new Date(endDay+'T12:00:00Z'),start=new Date(end);start.setUTCDate(start.getUTCDate()-90)
  const floor=typeof filters.from==='string'?new Date(filters.from+'T12:00:00Z'):null
  if(floor&&floor>start)start.setTime(floor.getTime())
  const map=new Map(report.days.filter(([d])=>d>=start.toISOString().slice(0,10)&&d<=endDay)),max=Math.max(0,...map.values())
  const thresholds=[...new Set(Array.from({length:4},(_,i)=>Math.ceil(max*(i+1)/4)))].filter(n=>n>0)
  const weight=(n:number)=>thresholds.length<=1?100:Math.round(30+70*thresholds.findIndex(t=>n<=t)/(thresholds.length-1))
  const grid=el('div');grid.className='ins-calendar';const monday=(start.getUTCDay()+6)%7
  const weekday=new Intl.DateTimeFormat(language,{weekday:'short',timeZone:'UTC'})
  for(let i=0;i<7;i++){
    const label=el('small',weekday.format(new Date(Date.UTC(2026,0,5+i,12))))
    label.className='ins-weekday';label.style.gridRow=String(i+1);label.style.gridColumn='1';grid.append(label)
  }
  const days=Math.round((end.getTime()-start.getTime())/86400000)+1
  for(let i=0;i<days;i++){
    const d=new Date(start);d.setUTCDate(start.getUTCDate()+i)
    const key=d.toISOString().slice(0,10),n=map.get(key)||0,label=dateName(key)+' · '+number(n)
    const cell=n?btn('',()=>inspect(label,{kind:'day',key})):el('span')
    cell.className='ins-day';cell.dataset.day=key;cell.dataset.count=String(n)
    cell.style.gridRow=String((i+monday)%7+1);cell.style.gridColumn=String(Math.floor((i+monday)/7)+2)
    cell.style.setProperty('--weight',weight(n)+'%');chartTooltip(cell,label)
    if(n)cell.ariaLabel=label
    grid.append(cell)
  }
  const legend=el('div');legend.className='ins-legend ins-heat-key'
  legend.ariaLabel=tr('Откликов за день','Submissions per day')
  legend.append(legendItem('0','var(--soft)'))
  thresholds.forEach((t,i)=>{
    const low=i?thresholds[i-1]+1:1
    const item=legendItem(low===t?number(t):number(low)+'–'+number(t),'var(--accent)')
    item.querySelector('i')!.style.setProperty('--swatch','color-mix(in srgb,var(--accent) '+weight(t)+'%,var(--soft))')
    legend.append(item)
  })
  box.append(grid,el('small',dateName(start.toISOString().slice(0,10))+' — '+dateName(endDay)),legend);return box
}

export function flow(report:Report,inspect:Inspect){
  const title=tr('Переходы между статусами','Status flow')
  const box=section(title,tr('До 12 частых прямых переходов. Толщина линии показывает число разных вакансий на каждом переходе; одна вакансия может учитываться в нескольких линиях. Архивирование не считается переходом.','Up to 12 frequent direct transitions. Ribbon width represents distinct applications per transition; one application may appear in several ribbons. Archiving does not change the path.'))
  if(!report.flow.length){box.append(empty());return box}
  const entries=report.flow.map(([s,d,value])=>({label:statusName(s)+' → '+statusName(d),value,facet:{kind:'flow',key:s,extra:d}}))
  const sides=[new Map<string,number>(),new Map<string,number>()]
  report.flow.forEach(([s,d,n])=>{for(const [i,k] of [s,d].entries())sides[i].set(k,(sides[i].get(k)||0)+n)})
  const height=Math.max(160,Math.max(sides[0].size,sides[1].size)*34+32),svg=plot(580,height,title)
  svg.classList.add('ins-flow')
  const sum=report.flow.reduce((s,r)=>s+r[2],0),k=(height-24-Math.max(sides[0].size,sides[1].size)*17)/sum
  const cursor=[new Map<string,number>(),new Map<string,number>()]
  sides.forEach((m,i)=>{
    let y=12
    for(const [key,value] of m){const thick=value*k;cursor[i].set(key,y)
      svg.append(svgNode('rect',{x:i?385:187,y,width:5,height:thick,rx:2,fill:'var(--muted)'}))
      const raw=statusName(key);text(svg,i?399:178,y+thick/2+4,raw.length>23?raw.slice(0,22)+'…':raw,i?'start':'end');y+=thick+17}
  })
  report.flow.forEach(([s,d,n],i)=>{
    const a=cursor[0].get(s)!,b=cursor[1].get(d)!,h=n*k
    cursor[0].set(s,a+h);cursor[1].set(d,b+h)
    const path=svgNode('path',{d:'M192 '+a+' C286 '+a+' 286 '+b+' 385 '+b+' l0 '+h+' C286 '+(b+h)+' 286 '+(a+h)+' 192 '+(a+h)+' Z',
      fill:i===0?'var(--accent)':'var(--muted)',opacity:i===0?.55:.29})
    const e=entries[i];clickMark(path,e.label+' · '+n,()=>inspect(e.label,e.facet));svg.append(path)
  })
  box.append(withTable(svg,entries,inspect));return box
}

export function scatter(report:Report,inspect:Inspect){
  const title=tr('Подготовка и выступление','Preparation vs performance')
  const box=section(title,tr('Одна точка на пару оценок. Размер отражает число этапов с обеими оценками.','One point per pair of scores. Larger circles represent more stages with both ratings.'))
  if(!report.scatter.length){box.append(empty());return box}
  const svg=plot(320,160,title),entries:Entry[]=[],max=Math.max(...report.scatter.map(r=>r[2]))
  for(let i=1;i<=5;i++){
    const x=46+(i-1)*58,y=118-(i-1)*23;text(svg,x,140,String(i),'middle');text(svg,24,y+3,String(i),'middle')
    svg.append(svgNode('line',{x1:40,x2:293,y1:y,y2:y,class:'ins-gridline'}))
  }
  for(const [p,r,n] of report.scatter){
    const desc=tr('Подготовка','Preparation')+' '+p+' · '+tr('Выступление','Performance')+' '+r
    const facet={kind:'scatter',key:String(p),extra:String(r)}
    const dot=svgNode('circle',{cx:46+(p-1)*58,cy:118-(r-1)*23,r:3+Math.sqrt(n/max)*7,fill:'var(--accent)'})
    clickMark(dot,desc+' · '+n,()=>inspect(desc,facet));svg.append(dot);entries.push({label:desc,value:n,facet})
  }
  box.append(withTable(svg,entries,inspect,tr('X: подготовка · Y: выступление','X: preparation · Y: performance')));return box
}

/** Shares, not raw counts: this comparison remains useful for unequal cohorts. */
export function compareOffers(a:Report,b:Report,inspect:(side:'A'|'B')=>void){
  const box=el('div');box.className='ins-compare'
  for(const [side,r] of [['A',a],['B',b]] as const){
    const {offers,submitted}=r.summary,p=percent(offers,submitted)
    const row=btn('',()=>inspect(side));row.disabled=!submitted
    row.ariaLabel=side+' · '+tr('Конверсия в оффер','Offer conversion')+' · '+p
    chartTooltip(row,row.ariaLabel+' · '+number(offers)+' / '+number(submitted))
    const rail=el('span'),fill=el('i');fill.style.width=(submitted?offers/submitted*100:0)+'%';rail.append(fill)
    row.append(el('b',side),rail,el('strong',p));box.append(row)
  }
  return box
}
