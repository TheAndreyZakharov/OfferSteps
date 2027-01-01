import { catalog, scopeKey, type ResumeScope } from './resume-scope'
import { dateName, tr } from './insight-model'

export type CohortFilter={from:string;until:string;source:string|null;resume:string|null;attentionDays:number}
export type CohortReport={counts:number[];silent:number;trend?:[string,number,number][];progress?:{as_of:string}}
export type Series={scope:ResumeScope;slot:number;report:CohortReport}
export type Datum={count:number;total:number;step:number;month?:string}
export type Axis={key:string;label:string;short:string;values:Datum[]}

export function overlaps(a:ResumeScope,b:ResumeScope):boolean {
  if(a.kind==='all'||b.kind==='all'||scopeKey(a)===scopeKey(b))return true
  const p=a.kind==='profile'?a:b.kind==='profile'?b:null
  const v=a.kind==='version'?a:b.kind==='version'?b:null
  return !!p&&!!v&&catalog().versions.some(x=>x.id===v.id&&x.profile_id===p.id)
}
export function monthFilter(f:CohortFilter,month?:string):CohortFilter{
  if(!month)return {...f}
  const first=month+'-01'
  const end=new Date(first+'T12:00:00Z');end.setUTCMonth(end.getUTCMonth()+1,0)
  const through=end.toISOString().slice(0,10)
  return {...f,from:f.from&&f.from>first?f.from:first,until:f.until&&f.until<through?f.until:through}
}
export function monthlyAxes(series:Series[],f:CohortFilter):Axis[]{
  const maps=series.map(s=>new Map((s.report.trend??[]).map(([m,n,o])=>[m,{count:o,total:n,step:3,month:m}])))
  const keys=maps.flatMap(m=>Array.from(m.keys())).sort()
  const last=f.until.slice(0,7)||keys.at(-1)
  if(!last)return []
  const start=new Date(last+'-01T12:00:00Z'),end=+start
  start.setUTCMonth(start.getUTCMonth()-23)
  const requested=f.from.slice(0,7)||keys[0]||last
  if(start.toISOString().slice(0,7)<requested)start.setTime(Date.parse(requested+'-01T12:00:00Z'))
  const axes:Axis[]=[]
  for(;+start<=end;start.setUTCMonth(start.getUTCMonth()+1)){
    const m=start.toISOString().slice(0,7)
    axes.push({key:m,label:dateName(m,true),short:dateName(m,true),values:maps.map(map=>map.get(m)??{count:0,total:0,step:3,month:m})})
  }
  return axes
}
export function milestoneAxes(series:Series[],names:string[]):Axis[]{
  const shorts=[tr('Отклики','Submitted'),tr('Приглаш.','Invited'),tr('Интервью','Interview'),tr('Офферы','Offers'),tr('Приняты','Accepted')]
  return names.map((label,i)=>({key:String(i),label,short:shorts[i]??label,values:series.map(s=>({
    count:i===5?s.report.silent:s.report.counts[i],total:s.report.counts[0],step:i
  }))}))
}
