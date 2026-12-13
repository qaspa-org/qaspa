"use client";
import { useEffect,useState } from "react";

type Motion = {previous:string;current:string;direction:"up"|"down"};
const units:Record<string,number>={" H/s":0," kH/s":3," MH/s":6," GH/s":9," TH/s":12," PH/s":15," EH/s":18};
function split(value:string){return /^([\d,]+)(?:\.(\d+))?(.*)$/.exec(value);}
export function rollDirection(previous:string,current:string):"up"|"down" {
  const a=split(previous),b=split(current);
  if(!a||!b)return "up";
  const precision=Math.max(a[2]?.length??0,b[2]?.length??0);
  const exact=(m:RegExpExecArray)=>BigInt(m[1].replaceAll(",","")+(m[2]??"").padEnd(precision,"0"))*10n**BigInt(units[m[3]]??0);
  return exact(b)<exact(a)?"down":"up";
}

export function rollingParts(value:string):{key:string;char:string;digit:boolean}[]{
  const m=split(value);
  if(!m)return [{key:"static",char:value,digit:false}];
  const whole=[...m[1]];
  let place=whole.filter(c=>/\d/.test(c)).length;
  const parts=whole.map(char=>{
    const digit=/\d/.test(char);
    return {key:digit?"i"+(--place):"separator"+place,char,digit};
  });
  if(m[2]){
    parts.push({key:"decimal",char:".",digit:false});
    for(const [i,char] of [...m[2]].entries())parts.push({key:"f"+i,char,digit:true});
  }
  if(m[3])parts.push({key:"unit",char:m[3],digit:false});
  return parts;
}

/** Keep exact values, with integer digits anchored to units and decimals to the decimal point. */
export function RollingValue({value}:{value:string}) {
  const [motion,setMotion]=useState<Motion>({previous:value,current:value,direction:"up"});
  useEffect(()=>setMotion(old=>old.current===value?old:{previous:old.current,current:value,direction:rollDirection(old.current,value)}),[value]);
  const previous=motion.current===value?motion.previous:motion.current;
  const flow=motion.current===value?motion.direction:rollDirection(previous,value);
  const oldDigits=new Map(rollingParts(previous).filter(part=>part.digit).map(part=>[part.key,part.char]));
  return <span className="qaspa-roll" data-direction={flow}>
    <span className="qaspa-roll__sr">{value}</span>
    <span className="qaspa-roll__visual" aria-hidden="true">
      {rollingParts(value).map(({key,char,digit})=>{
        if(!digit)return <span key={key}>{char}</span>;
        const from=oldDigits.get(key);
        return <span className="qaspa-roll__digit" key={key}>
          {from!==undefined&&from!==char?<span key={from+"-"+char} className="qaspa-roll__track">
            <span className="qaspa-roll__out">{from}</span><span className="qaspa-roll__motion">{char}</span>
          </span>:char}
        </span>;
      })}
    </span>
  </span>;
}
