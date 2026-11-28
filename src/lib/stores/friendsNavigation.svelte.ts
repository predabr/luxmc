type FriendsTab = "all" | "online" | "pending" | "add" | "p2p" | "blocked";

export const friendsNavigation = $state<{ tab: FriendsTab }>({ tab: "all" });
