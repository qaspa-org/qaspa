import { socket, useSocketConnected } from "../api/socket";
import { useEffect, useRef } from "react";

const roomReferences = new Map<string,number>();
function rejoinRooms(){for(const room of roomReferences.keys())socket.emit("join-room",room);}
socket.on("connect",rejoinRooms);

export function acquireSocketRoom(room:string):()=>void {
  const count=roomReferences.get(room)??0;
  roomReferences.set(room,count+1);
  if(count===0&&socket.connected)socket.emit("join-room",room);
  let released=false;
  return ()=>{
    if(released)return;
    released=true;
    const current=roomReferences.get(room)??0;
    if(current<=1){roomReferences.delete(room);if(socket.connected)socket.emit("leave-room",room);}
    else roomReferences.set(room,current-1);
  };
}

interface UseSocketRoomOptions<T>{room:string;eventName:string;onMessage:(message:T)=>void;}
export const useSocketRoom=<T,>({room,eventName,onMessage}:UseSocketRoomOptions<T>)=>{
  const {connected}=useSocketConnected();
  const callback=useRef(onMessage);
  useEffect(()=>{callback.current=onMessage;},[onMessage]);
  useEffect(()=>{
    const handle=(message:T)=>callback.current(message);
    socket.on(eventName,handle);
    const release=acquireSocketRoom(room);
    return()=>{socket.off(eventName,handle);release();};
  },[room,eventName]);
  return {connected};
};
