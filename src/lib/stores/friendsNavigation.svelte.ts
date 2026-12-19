type FriendsTab = "all" | "online" | "pending" | "community" | "add" | "p2p" | "blocked";

export const friendsNavigation = $state<{ tab: FriendsTab }>({ tab: "all" });
