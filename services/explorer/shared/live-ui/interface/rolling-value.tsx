"use client";
import { useEffect,useState } from "react";

type Motion = {previous:string;current:string;direction:"up"|"down"};
function direction(previous:string,current:string):"up"|"down" {
  const number=(s:string)=>s.match(/^[\d,]+(?:\.\d+)?/)?.[0].replaceAll(",","");
  const a=number(previous),b=number(current);
  if(!a||!b)return "up";
  const unit=(s:string)=>({ " H/s":0," kH/s":3," MH/s":6," GH/s":9," TH/s":12," PH/s":15," EH/s":18 } as Record<string,number>)[s.slice(s.match(/^[\d,]+(?:\.\d+)?/)![0].length)]??0;
  const [aw,af=""]=a.split("."),[bw,bf=""]=b.split(".");
  const precision=Math.max(af.length,bf.length);
  const exact=(w:string,f:string,u:number)=>BigInt(w+f.padEnd(precision,"0"))*10n**BigInt(u);
  return exact(bw,bf,unit(current))<exact(aw,af,unit(previous))?"down":"up";
}

/** Exact text stays accessible; only changed decimal digits roll, never fake intermediate amounts. */
export function RollingValue({value}:{value:string}) {
  const [motion,setMotion]=useState<Motion>({previous:value,current:value,direction:"up"});
  useEffect(()=>setMotion(old=>old.current===value?old:{previous:old.current,current:value,direction:direction(old.current,value)}),[value]);
  const previous=motion.current===value?motion.previous:motion.current;
  const flow=motion.current===value?motion.direction:direction(previous,value);
  const previousDigits=[...previous].filter(c=>/\d/.test(c));
  const digits=[...value].filter(c=>/\d/.test(c));
  let index=0;
  return <span className="qaspa-roll" data-direction={flow} aria-label={value}>
    <span className="qaspa-roll__sr">{value}</span>
    <span className="qaspa-roll__visual" aria-hidden="true">
      {[...value].map((char,i)=>{
        if(!/\d/.test(char))return <span key={"separator"+i}>{char}</span>;
        const digitIndex=index++, from=previousDigits[previousDigits.length-digits.length+digitIndex];
        return <span className="qaspa-roll__digit" key={"digit"+(digits.length-digitIndex)}>
          {from!==undefined&&from!==char?<span key={from+"-"+char} className="qaspa-roll__motion">{char}</span>:char}
        </span>;
      })}
    </span>
  </span>;
}
