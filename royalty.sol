// SPDX-License-Identifier: MIT
pragma solidity ^0.8.17;

contract SongRoyalty {
    string public workId;                  // mp3 fingerprint or CID
    address payable public artist;         // where payments go

    event PaymentReceived(address indexed from, uint256 amount);

    constructor(string memory _workId, address payable _artist) {
        require(_artist != address(0), "artist required");
        workId = _workId;
        artist = _artist;
    }

    // Any funds sent to this contract are forwarded to the artist
    receive() external payable {
        emit PaymentReceived(msg.sender, msg.value);
        (bool ok, ) = artist.call{value: msg.value}("");
        require(ok, "forward failed");
    }
}
