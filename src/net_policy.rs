//! Connection family policy. The OS remains offline until explicitly enabled.
//! A caller must establish reachability and apply timeouts; this does not open sockets.
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Family { V6, V4 }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum State { Offline, Unavailable, Try(Family), Connected(Family), Blocked }
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum ResultKind { Connected, TransportFailure, AuthenticationFailure }
pub struct Policy { pub enabled:bool, pub ipv6_ready:bool, pub ipv4_ready:bool }
impl Policy {
    pub fn first(&self)->State {
        if !self.enabled { State::Offline }
        else if self.ipv6_ready { State::Try(Family::V6) }
        else if self.ipv4_ready { State::Try(Family::V4) }
        else { State::Unavailable }
    }
    pub fn finish(&self, prior:State, result:ResultKind)->State {
        if !self.enabled {return State::Offline}
        let State::Try(family)=prior else{return State::Blocked};
        if (family==Family::V6&&!self.ipv6_ready)||(family==Family::V4&&!self.ipv4_ready){return State::Unavailable}
        match result {
            ResultKind::Connected=>State::Connected(family),
            ResultKind::AuthenticationFailure=>State::Blocked,
            ResultKind::TransportFailure if family==Family::V6&&self.ipv4_ready=>State::Try(Family::V4),
            ResultKind::TransportFailure=>State::Unavailable,
        }
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn ordering(){
        for enabled in [false,true] {for ipv6_ready in [false,true]{for ipv4_ready in [false,true]{
            let p=Policy{enabled,ipv6_ready,ipv4_ready};
            let expected=if !enabled{State::Offline}else if ipv6_ready{State::Try(Family::V6)}else if ipv4_ready{State::Try(Family::V4)}else{State::Unavailable};
            assert_eq!(p.first(),expected);
        }}}
    }
    #[test]fn fallback(){
        let p=Policy{enabled:true,ipv6_ready:true,ipv4_ready:true};
        let s=p.first();
        assert_eq!(p.finish(s,ResultKind::Connected),State::Connected(Family::V6));
        assert_eq!(p.finish(s,ResultKind::AuthenticationFailure),State::Blocked);
        let f=p.finish(s,ResultKind::TransportFailure);assert_eq!(f,State::Try(Family::V4));
        assert_eq!(p.finish(f,ResultKind::Connected),State::Connected(Family::V4));
        assert_eq!(p.finish(f,ResultKind::TransportFailure),State::Unavailable);
        assert_eq!(p.finish(State::Offline,ResultKind::Connected),State::Blocked);
    }
}
